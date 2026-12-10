//! Payments service: the `payments` consumer of the sale saga, with
//! `/health`, `/ready` and `/metrics` on `ADMIN_ADDR` (default `:9092`).
//!
//! ```text
//! docker compose up -d postgres nats
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//! NATS_URL=nats://localhost:4222 cargo run -p taquilla-payments
//! ```

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use serde::Deserialize;
use taquilla_domain::clock::SystemClock;
use taquilla_events::bus;
use taquilla_payments::gateway::SimulatedGateway;
use taquilla_payments::saga::{CONSUMER, PaymentsHandler, SUBJECTS};
use taquilla_service::admin::{self, Checks};
use taquilla_service::{
    Secret, config, connect_postgres, probe, prometheus, shutdown_signal, telemetry,
};
use tokio_util::sync::CancellationToken;

/// Settings, from environment variables of the same name in capitals.
#[derive(Debug, Deserialize)]
struct Config {
    /// PostgreSQL.
    database_url: Secret,
    /// NATS: a consumer without a bus has nothing to do, so it is required.
    nats_url: String,
    /// Longest time a charge may take, in milliseconds.
    #[serde(default = "default_timeout_ms")]
    payments_timeout_ms: u64,
    /// Charges in progress at once. Each one holds a database connection
    /// while it waits for the gateway, so keep it below the pool size (10).
    #[serde(default = "default_concurrency")]
    payments_concurrency: usize,
    /// `/health`, `/ready` and `/metrics`.
    #[serde(default = "default_admin_addr")]
    admin_addr: String,
}

const fn default_timeout_ms() -> u64 {
    2_000
}

const fn default_concurrency() -> usize {
    8
}

fn default_admin_addr() -> String {
    "0.0.0.0:9092".into()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config: Config = config::from_env()?;
    probe::exit_if_health_check(&config.admin_addr).await;
    let telemetry = telemetry::init("payments")?;
    let metrics = prometheus::install()?;
    tracing::info!(?config, "payments starting");

    let pool = connect_postgres(config.database_url.expose()).await?;
    let js = bus::connect(&config.nats_url)
        .await
        .context("cannot connect to NATS")?;
    bus::ensure_stream(&js)
        .await
        .context("cannot create the stream")?;

    let token = CancellationToken::new();
    let checks = Checks {
        postgres: Some(pool.clone()),
        nats: Some(js.client()),
        metrics: Some(metrics),
    };
    let admin = admin::serve(&config.admin_addr, checks, token.clone().cancelled_owned()).await?;
    let relay = bus::spawn_relay(pool.clone(), js.clone(), token.clone());
    let timeout = Duration::from_millis(config.payments_timeout_ms);
    let handler = PaymentsHandler::new(SimulatedGateway, timeout, Arc::new(SystemClock))
        .with_concurrency(config.payments_concurrency);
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
    admin.await.context("the admin server panicked")?;
    tracing::info!("payments stopped");
    telemetry.shutdown();
    Ok(())
}
