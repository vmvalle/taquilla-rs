//! Notifications service: the `notifications` consumer, with `/health`,
//! `/ready` and `/metrics` on `ADMIN_ADDR` (default `:9093`).
//!
//! ```text
//! docker compose up -d postgres nats
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//! NATS_URL=nats://localhost:4222 cargo run -p taquilla-notifications
//! ```

use anyhow::Context;
use serde::Deserialize;
use taquilla_events::bus;
use taquilla_notifications::{CONSUMER, NotificationsHandler, SUBJECTS};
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
    /// NATS.
    nats_url: String,
    /// `/health`, `/ready` and `/metrics`.
    #[serde(default = "default_admin_addr")]
    admin_addr: String,
}

fn default_admin_addr() -> String {
    "0.0.0.0:9093".into()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config: Config = config::from_env()?;
    probe::exit_if_health_check(&config.admin_addr).await;
    let telemetry = telemetry::init("notifications")?;
    let metrics = prometheus::install()?;
    tracing::info!(?config, "notifications starting");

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
    // No relay: this service writes no events.
    let consumer = bus::spawn_consumer(
        js,
        CONSUMER,
        &SUBJECTS,
        pool,
        NotificationsHandler,
        token.clone(),
    )
    .await
    .map_err(|error| anyhow::anyhow!("cannot start the consumer: {error}"))?;
    tracing::info!("notifications running");

    shutdown_signal().await;
    token.cancel();
    consumer.await.context("the consumer panicked")?;
    admin.await.context("the admin server panicked")?;
    tracing::info!("notifications stopped");
    telemetry.shutdown();
    Ok(())
}
