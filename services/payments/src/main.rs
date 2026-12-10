//! Payments service: the `payments` consumer of the sale saga.
//!
//! ```text
//! docker compose up -d postgres nats
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//! NATS_URL=nats://localhost:4222 cargo run -p taquilla-payments
//! ```

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use taquilla_domain::clock::SystemClock;
use taquilla_events::bus;
use taquilla_payments::gateway::SimulatedGateway;
use taquilla_payments::saga::{CONSUMER, PaymentsHandler, SUBJECTS};
use taquilla_service::{connect_postgres, init_tracing, require_env, shutdown_signal};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();
    let pool = connect_postgres(&require_env("DATABASE_URL")?).await?;
    // A consumer without a bus has nothing to do: NATS is required here.
    let js = bus::connect(&require_env("NATS_URL")?)
        .await
        .context("cannot connect to NATS")?;
    bus::ensure_stream(&js)
        .await
        .context("cannot create the stream")?;

    let token = CancellationToken::new();
    let relay = bus::spawn_relay(pool.clone(), js.clone(), token.clone());
    let handler = PaymentsHandler::new(
        SimulatedGateway,
        Duration::from_secs(2),
        Arc::new(SystemClock),
    );
    let consumer = bus::spawn_consumer(js, CONSUMER, &SUBJECTS, pool, handler, token.clone())
        .await
        .map_err(|error| anyhow::anyhow!("cannot start the consumer: {error}"))?;
    tracing::info!("payments running");

    shutdown_signal().await;
    // Orderly: the consumer finishes the message in hand (a charge is never
    // left half recorded) and the relay its pass.
    token.cancel();
    consumer.await.context("the consumer panicked")?;
    relay.await.context("the relay panicked")?;
    tracing::info!("payments stopped");
    Ok(())
}
