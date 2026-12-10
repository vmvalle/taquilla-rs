//! Booking service. Until the gRPC API of chapter 13 it only runs the
//! expiration job against PostgreSQL.
//!
//! ```text
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla cargo run -p taquilla-booking
//! ```

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use taquilla_booking::MIGRATOR;
use taquilla_booking::expiration::expiration_loop;
use taquilla_domain::clock::SystemClock;
use tokio_util::sync::CancellationToken;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if std::env::args().any(|arg| arg == "--version") {
        println!("{}", taquilla_domain::version());
        return Ok(());
    }
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let url = std::env::var("DATABASE_URL").context("DATABASE_URL is required")?;
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        .connect(&url)
        .await
        .context("cannot connect to PostgreSQL")?;
    MIGRATOR
        .run(&pool)
        .await
        .context("cannot apply the migrations")?;

    let token = CancellationToken::new();
    let job = tokio::spawn(expiration_loop(
        pool,
        Arc::new(SystemClock),
        Duration::from_secs(5),
        token.clone(),
    ));
    tracing::info!("booking service running; Ctrl+C to stop");

    tokio::signal::ctrl_c()
        .await
        .context("cannot listen for Ctrl+C")?;
    token.cancel();
    let expired = job.await.context("the expiration job panicked")?;
    tracing::info!(expired, "booking service stopped");
    Ok(())
}
