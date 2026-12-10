//! `/health`, `/ready` and `/metrics`, for orchestrators and Prometheus.
//!
//! - `/health`: the process is alive. Always 200 while it can answer.
//! - `/ready`: it can do its job right now: PostgreSQL answers and, if the
//!   service uses it, NATS is connected. 503 otherwise, so a load balancer
//!   stops sending it traffic without killing it.
//! - `/metrics`: the Prometheus text format.

use std::time::Duration;

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use metrics_exporter_prometheus::PrometheusHandle;
use sqlx::PgPool;
use tokio::net::TcpListener;

/// What `/ready` checks.
#[derive(Debug, Clone, Default)]
pub struct Checks {
    /// The database, if the service has one.
    pub postgres: Option<PgPool>,
    /// The bus, if the service uses it.
    pub nats: Option<async_nats::Client>,
    /// Renders `/metrics`; without it the route answers 404.
    pub metrics: Option<PrometheusHandle>,
}

/// `/ready` and `/metrics`, to merge into a service's router (which
/// already answers `/health`).
pub fn routes(checks: Checks) -> Router {
    Router::new()
        .route("/ready", get(ready))
        .route("/metrics", get(render))
        .with_state(checks)
}

async fn ready(State(checks): State<Checks>) -> (StatusCode, String) {
    let mut problems = Vec::new();
    if let Some(pool) = &checks.postgres {
        let ping = tokio::time::timeout(
            Duration::from_secs(1),
            sqlx::query("select 1").execute(pool),
        )
        .await;
        if !matches!(ping, Ok(Ok(_))) {
            problems.push("postgres");
        }
    }
    if let Some(nats) = &checks.nats
        && nats.connection_state() != async_nats::connection::State::Connected
    {
        problems.push("nats");
    }
    if problems.is_empty() {
        (StatusCode::OK, "ready".into())
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            format!("not ready: {}", problems.join(", ")),
        )
    }
}

async fn render(State(checks): State<Checks>) -> (StatusCode, String) {
    match &checks.metrics {
        Some(handle) => (StatusCode::OK, handle.render()),
        None => (StatusCode::NOT_FOUND, "no metrics".into()),
    }
}

/// Serves `/health` and [`routes`] on `addr` until `shutdown` completes. For services
/// whose main protocol is not HTTP (gRPC, or a consumer with no API).
///
/// # Errors
/// If `addr` cannot be bound.
pub async fn serve(
    addr: &str,
    checks: Checks,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<tokio::task::JoinHandle<()>> {
    let listener = TcpListener::bind(addr).await?;
    tracing::info!(addr = %listener.local_addr()?, "admin endpoints listening");
    Ok(tokio::spawn(async move {
        let app = routes(checks).route("/health", get(|| async { "ok" }));
        if let Err(error) = axum::serve(listener, app)
            .with_graceful_shutdown(shutdown)
            .await
        {
            tracing::error!(%error, "admin server failed");
        }
    }))
}
