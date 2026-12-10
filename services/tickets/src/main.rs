//! Tickets service: the `tickets` consumer plus its REST API on
//! `TICKETS_ADDR` (default `0.0.0.0:3002`).
//!
//! ```text
//! docker compose up -d postgres nats
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//! NATS_URL=nats://localhost:4222 \
//! TICKETS_KEYS=k1:$(openssl rand -hex 32) cargo run -p taquilla-tickets
//! ```

use std::sync::Arc;

use anyhow::Context;
use taquilla_domain::clock::SystemClock;
use taquilla_events::bus;
use taquilla_service::{connect_postgres, init_tracing, require_env, shutdown_signal};
use taquilla_tickets::api::{AppState, app};
use taquilla_tickets::saga::{CONSUMER, SUBJECTS, TicketsHandler};
use taquilla_tickets::signing::SigningKeys;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();
    // The keys come from the environment (in production, from a secrets
    // manager), never from the code.
    let keys = SigningKeys::parse(&require_env("TICKETS_KEYS")?).context("invalid TICKETS_KEYS")?;
    tracing::info!(?keys, "signing keys loaded");
    let pool = connect_postgres(&require_env("DATABASE_URL")?).await?;
    let js = bus::connect(&require_env("NATS_URL")?)
        .await
        .context("cannot connect to NATS")?;
    bus::ensure_stream(&js)
        .await
        .context("cannot create the stream")?;

    let token = CancellationToken::new();
    let relay = bus::spawn_relay(pool.clone(), js.clone(), token.clone());
    let handler = TicketsHandler::new(Arc::new(SystemClock));
    let consumer = bus::spawn_consumer(
        js,
        CONSUMER,
        &SUBJECTS,
        pool.clone(),
        handler,
        token.clone(),
    )
    .await
    .map_err(|error| anyhow::anyhow!("cannot start the consumer: {error}"))?;

    let addr = std::env::var("TICKETS_ADDR").unwrap_or_else(|_| "0.0.0.0:3002".into());
    let listener = TcpListener::bind(&addr)
        .await
        .with_context(|| format!("cannot listen on {addr}"))?;
    tracing::info!(addr = %listener.local_addr()?, "tickets listening");
    axum::serve(listener, app(AppState::new(pool, keys)))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;

    token.cancel();
    consumer.await.context("the consumer panicked")?;
    relay.await.context("the relay panicked")?;
    tracing::info!("tickets stopped");
    Ok(())
}
