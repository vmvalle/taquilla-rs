//! What every Taquilla service shares, written once:
//!
//! - [`config`]: settings from environment variables, checked at start-up,
//!   with secrets that never reach a log.
//! - [`telemetry`]: structured logs (JSON in containers) and, optionally,
//!   traces exported to an OpenTelemetry collector.
//! - [`prometheus`]: metrics in the Prometheus format and the HTTP
//!   middleware that measures every route.
//! - [`admin`]: `/health`, `/ready` and `/metrics`.
//! - [`probe`]: the `--health` flag that container health checks run.
//! - [`connect_postgres`] and [`shutdown_signal`].

use std::time::Duration;

use anyhow::Context;
use sqlx::PgPool;
use sqlx::migrate::Migrator;
use sqlx::postgres::PgPoolOptions;

pub mod admin;
pub mod config;
pub mod probe;
pub mod prometheus;
pub mod telemetry;

pub use config::Secret;

/// Every migration of `migrations/`, for the services that do not embed
/// them already.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

/// The value of a required environment variable.
///
/// # Errors
/// If it is not set, naming it.
pub fn require_env(name: &str) -> anyhow::Result<String> {
    std::env::var(name).with_context(|| format!("{name} is required"))
}

/// Opens a small pool and applies the pending migrations.
///
/// # Errors
/// If PostgreSQL cannot be reached or a migration fails.
pub async fn connect_postgres(url: &str) -> anyhow::Result<PgPool> {
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        // SQLx already pings each connection on release (chapter 17).
        .test_before_acquire(false)
        .connect(url)
        .await
        .context("cannot connect to PostgreSQL")?;
    MIGRATOR
        .run(&pool)
        .await
        .context("cannot apply the migrations")?;
    Ok(pool)
}

/// Waits for Ctrl+C or SIGTERM (what Docker sends to stop a container).
pub async fn shutdown_signal() {
    let ctrl_c = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
    tracing::info!("shutdown signal received");
}
