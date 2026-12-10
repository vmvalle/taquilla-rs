//! Catalog service: a REST API over PostgreSQL, or over memory.
//!
//! ```text
//! cargo run -p taquilla-catalog                 # in memory, on 0.0.0.0:3000
//! cargo run -p taquilla-catalog -- --version    # prints the version
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla cargo run -p taquilla-catalog
//! # plus NATS_URL=nats://localhost:4222 to relay the outbox to the bus
//! CATALOG_ADDR=127.0.0.1:8080 CATALOG_SEED=data/seed.json cargo run -p taquilla-catalog
//! ```

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use taquilla_catalog::repository::MIGRATOR;
use taquilla_catalog::{AppState, CatalogRepository, MemoryRepository, PgRepository, app};
use taquilla_domain::catalog::Catalog;
use taquilla_domain::clock::{Clock, SystemClock};
use taquilla_events::bus;
use tokio::net::TcpListener;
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

    let addr = std::env::var("CATALOG_ADDR").unwrap_or_else(|_| "0.0.0.0:3000".into());
    let seed = std::env::var("CATALOG_SEED").unwrap_or_else(|_| "data/seed.json".into());
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);

    // Two concrete types, so two calls to the generic `serve`: each branch
    // compiles its own copy of the router.
    if let Ok(url) = std::env::var("DATABASE_URL") {
        let pool = connect(&url).await?;
        let token = CancellationToken::new();
        let nats = bus::connect_from_env()
            .await
            .map_err(|error| anyhow::anyhow!("cannot connect to NATS: {error}"))?;
        let relay = nats.map(|js| bus::spawn_relay(pool.clone(), js, token.clone()));
        let repo = PgRepository::new(pool);
        if is_empty(&repo).await? {
            for show in load_seed(&seed).await?.shows() {
                repo.publish(show.clone()).await?;
            }
            tracing::info!(seed, "empty database seeded");
        }
        serve(&addr, AppState::new(repo, clock)).await?;
        // Orderly shutdown: the relay finishes its pass before exiting.
        token.cancel();
        if let Some(relay) = relay {
            relay.await.context("the outbox relay panicked")?;
        }
        Ok(())
    } else {
        let catalog = load_seed(&seed).await?;
        tracing::info!(shows = catalog.len(), "no DATABASE_URL: catalog in memory");
        serve(&addr, AppState::new(MemoryRepository::new(catalog), clock)).await
    }
}

/// Opens the pool and applies the pending migrations.
///
/// A small pool: each PostgreSQL connection is a server process. Size it
/// for the database, not for the number of tasks.
async fn connect(url: &str) -> anyhow::Result<sqlx::PgPool> {
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        .connect(url)
        .await
        .context("cannot connect to PostgreSQL")?;
    MIGRATOR
        .run(&pool)
        .await
        .context("cannot apply the migrations")?;
    Ok(pool)
}

async fn is_empty(repo: &PgRepository) -> anyhow::Result<bool> {
    let any: bool = sqlx::query_scalar("select exists (select 1 from shows)")
        .fetch_one(repo.pool())
        .await?;
    Ok(!any)
}

async fn load_seed(path: &str) -> anyhow::Result<Catalog> {
    let json = tokio::fs::read_to_string(path)
        .await
        .with_context(|| format!("cannot read the catalog seed at {path}"))?;
    Catalog::from_json(&json).with_context(|| format!("{path} is not a valid catalog"))
}

async fn serve<R: CatalogRepository>(addr: &str, state: AppState<R>) -> anyhow::Result<()> {
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("cannot listen on {addr}"))?;
    tracing::info!(addr = %listener.local_addr()?, "catalog listening");

    // `with_graceful_shutdown`: on the signal, stop accepting connections
    // and let the requests in progress finish.
    axum::serve(listener, app(state))
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;
    tracing::info!("catalog stopped");
    Ok(())
}

/// Ctrl+C, or SIGTERM (what Docker and Kubernetes send to stop a container).
async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::warn!(%error, "cannot listen for Ctrl+C");
            std::future::pending::<()>().await;
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(error) => {
                tracing::warn!(%error, "cannot listen for SIGTERM");
                std::future::pending::<()>().await;
            }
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
