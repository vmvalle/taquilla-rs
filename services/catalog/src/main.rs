//! Catalog service: a REST API over the in-memory catalog.
//!
//! ```text
//! cargo run -p taquilla-catalog                 # listens on 0.0.0.0:3000
//! cargo run -p taquilla-catalog -- --version    # prints the version
//! CATALOG_ADDR=127.0.0.1:8080 CATALOG_SEED=data/seed.json cargo run -p taquilla-catalog
//! ```

use std::sync::Arc;

use anyhow::Context;
use taquilla_catalog::{AppState, app};
use taquilla_domain::catalog::Catalog;
use taquilla_domain::clock::SystemClock;
use tokio::net::TcpListener;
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

    let json = tokio::fs::read_to_string(&seed)
        .await
        .with_context(|| format!("cannot read the catalog seed at {seed}"))?;
    let catalog =
        Catalog::from_json(&json).with_context(|| format!("{seed} is not a valid catalog"))?;
    let shows = catalog.len();
    let state = AppState::new(catalog, Arc::new(SystemClock));

    let listener = TcpListener::bind(&addr)
        .await
        .with_context(|| format!("cannot listen on {addr}"))?;
    tracing::info!(addr = %listener.local_addr()?, shows, "catalog listening");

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
