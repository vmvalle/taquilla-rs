//! Notifications service: the `notifications` consumer.
//!
//! ```text
//! docker compose up -d postgres nats
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//! NATS_URL=nats://localhost:4222 cargo run -p taquilla-notifications
//! ```

use anyhow::Context;
use taquilla_events::bus;
use taquilla_notifications::{CONSUMER, NotificationsHandler, SUBJECTS};
use taquilla_service::{connect_postgres, init_tracing, require_env, shutdown_signal};
use tokio_util::sync::CancellationToken;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();
    let pool = connect_postgres(&require_env("DATABASE_URL")?).await?;
    let js = bus::connect(&require_env("NATS_URL")?)
        .await
        .context("cannot connect to NATS")?;
    bus::ensure_stream(&js)
        .await
        .context("cannot create the stream")?;

    // No relay: this service writes no events.
    let token = CancellationToken::new();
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
    tracing::info!("notifications stopped");
    Ok(())
}
