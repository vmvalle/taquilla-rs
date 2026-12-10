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
use axum::middleware;
use serde::Deserialize;
use taquilla_domain::clock::SystemClock;
use taquilla_events::bus;
use taquilla_service::admin::{self, Checks};
use taquilla_service::{
    Secret, config, connect_postgres, probe, prometheus, shutdown_signal, telemetry,
};
use taquilla_tickets::api::{AppState, app};
use taquilla_tickets::saga::{CONSUMER, SUBJECTS, TicketsHandler};
use taquilla_tickets::signing::SigningKeys;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

/// Settings, from environment variables of the same name in capitals.
#[derive(Debug, Deserialize)]
struct Config {
    /// PostgreSQL.
    database_url: Secret,
    /// NATS.
    nats_url: String,
    /// Signing keys, `id:hex,...`; the first one signs. From the
    /// environment (in production, a secrets manager), never from the code.
    tickets_keys: Secret,
    /// Where the API listens.
    #[serde(default = "default_addr")]
    tickets_addr: String,
}

fn default_addr() -> String {
    "0.0.0.0:3002".into()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config: Config = config::from_env()?;
    probe::exit_if_health_check(&config.tickets_addr).await;
    let telemetry = telemetry::init("tickets")?;
    let metrics = prometheus::install()?;
    tracing::info!(?config, "tickets starting");
    let keys = SigningKeys::parse(config.tickets_keys.expose()).context("invalid TICKETS_KEYS")?;
    tracing::info!(?keys, "signing keys loaded");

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

    let listener = TcpListener::bind(&config.tickets_addr)
        .await
        .with_context(|| format!("cannot listen on {}", config.tickets_addr))?;
    tracing::info!(addr = %listener.local_addr()?, "tickets listening");
    let app = app(AppState::new(pool, keys))
        .merge(admin::routes(checks))
        .layer(middleware::from_fn(prometheus::track));
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;

    token.cancel();
    consumer.await.context("the consumer panicked")?;
    relay.await.context("the relay panicked")?;
    tracing::info!("tickets stopped");
    telemetry.shutdown();
    Ok(())
}
