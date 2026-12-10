//! Catalog service: a REST API over PostgreSQL, or over memory.
//!
//! ```text
//! cargo run -p taquilla-catalog                 # in memory, on 0.0.0.0:3000
//! cargo run -p taquilla-catalog -- --version    # prints the version
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla cargo run -p taquilla-catalog
//! # plus NATS_URL=nats://localhost:4222 to relay the outbox to the bus
//! CATALOG_ADDR=127.0.0.1:8080 CATALOG_SEED=data/seed.json cargo run -p taquilla-catalog
//! LOG_FORMAT=json cargo run -p taquilla-catalog  # one JSON object per log line
//! cargo run -p taquilla-catalog -- --health     # exit code 0 if /ready answers 200
//! ```

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use axum::middleware;
use serde::Deserialize;
use sqlx::postgres::PgPoolOptions;
use taquilla_catalog::repository::MIGRATOR;
use taquilla_catalog::{AppState, CatalogRepository, MemoryRepository, PgRepository, app};
use taquilla_domain::catalog::Catalog;
use taquilla_domain::clock::{Clock, SystemClock};
use taquilla_events::bus;
use taquilla_service::admin::{self, Checks};
use taquilla_service::{Secret, config, probe, prometheus, shutdown_signal, telemetry};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;

/// Settings, from environment variables of the same name in capitals.
#[derive(Debug, Deserialize)]
struct Config {
    /// Where to listen (`CATALOG_ADDR`).
    #[serde(default = "default_addr")]
    catalog_addr: String,
    /// The JSON catalog that seeds an empty database (`CATALOG_SEED`).
    #[serde(default = "default_seed")]
    catalog_seed: String,
    /// PostgreSQL; without it the catalog lives in memory.
    database_url: Option<Secret>,
    /// NATS; without it the events wait in the outbox.
    nats_url: Option<String>,
}

fn default_addr() -> String {
    "0.0.0.0:3000".into()
}

fn default_seed() -> String {
    "data/seed.json".into()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if std::env::args().any(|arg| arg == "--version") {
        println!("{}", taquilla_domain::version());
        return Ok(());
    }
    let config: Config = config::from_env()?;
    probe::exit_if_health_check(&config.catalog_addr).await;
    let telemetry = telemetry::init("catalog")?;
    let metrics = prometheus::install()?;
    tracing::info!(?config, "catalog starting");
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);

    // Two concrete types, so two calls to the generic `serve`: each branch
    // compiles its own copy of the router.
    let result = if let Some(url) = &config.database_url {
        let pool = connect(url.expose()).await?;
        let token = CancellationToken::new();
        let nats = bus::connect_optional(config.nats_url.as_deref())
            .await
            .map_err(|error| anyhow::anyhow!("cannot connect to NATS: {error}"))?;
        let checks = Checks {
            postgres: Some(pool.clone()),
            nats: nats.as_ref().map(async_nats::jetstream::Context::client),
            metrics: Some(metrics),
        };
        let relay = nats.map(|js| bus::spawn_relay(pool.clone(), js, token.clone()));
        let repo = PgRepository::new(pool);
        if is_empty(&repo).await? {
            for show in load_seed(&config.catalog_seed).await?.shows() {
                repo.publish(show.clone()).await?;
            }
            tracing::info!(seed = config.catalog_seed, "empty database seeded");
        }
        serve(&config.catalog_addr, AppState::new(repo, clock), checks).await?;
        // Orderly shutdown: the relay finishes its pass before exiting.
        token.cancel();
        if let Some(relay) = relay {
            relay.await.context("the outbox relay panicked")?;
        }
        Ok(())
    } else {
        let catalog = load_seed(&config.catalog_seed).await?;
        tracing::info!(shows = catalog.len(), "no DATABASE_URL: catalog in memory");
        let checks = Checks {
            metrics: Some(metrics),
            ..Checks::default()
        };
        serve(
            &config.catalog_addr,
            AppState::new(MemoryRepository::new(catalog), clock),
            checks,
        )
        .await
    };
    telemetry.shutdown();
    result
}

/// Opens the pool and applies the pending migrations.
///
/// A small pool: each PostgreSQL connection is a server process. Size it
/// for the database, not for the number of tasks.
async fn connect(url: &str) -> anyhow::Result<sqlx::PgPool> {
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        // SQLx already pings every connection when it goes back to the pool;
        // a second ping on the way out costs one more round trip per query.
        // Chapter 17 measures it.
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

async fn serve<R: CatalogRepository>(
    addr: &str,
    state: AppState<R>,
    checks: Checks,
) -> anyhow::Result<()> {
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("cannot listen on {addr}"))?;
    tracing::info!(addr = %listener.local_addr()?, "catalog listening");

    // `/ready` and `/metrics` next to the API, and every route measured.
    let app = app(state)
        .merge(admin::routes(checks))
        .layer(middleware::from_fn(prometheus::track));
    // `with_graceful_shutdown`: on the signal, stop accepting connections
    // and let the requests in progress finish.
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;
    tracing::info!("catalog stopped");
    Ok(())
}
