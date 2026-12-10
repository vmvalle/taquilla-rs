//! Public REST gateway on `GATEWAY_ADDR` (default `0.0.0.0:8080`), in front
//! of the booking service at `BOOKING_URL` (default `http://127.0.0.1:50051`).
//!
//! ```text
//! cargo run -p taquilla-gateway
//! cargo run -p taquilla-gateway -- --health   # exit code 0 if /ready answers 200
//! ```

use std::time::Duration;

use anyhow::Context;
use axum::middleware;
use serde::Deserialize;
use taquilla_gateway::{AppState, app};
use taquilla_proto::booking::v1::booking_client::BookingClient;
use taquilla_service::admin::{self, Checks};
use taquilla_service::{config, probe, prometheus, shutdown_signal, telemetry};
use tokio::net::TcpListener;
use tonic::transport::Endpoint;

/// Settings, from environment variables of the same name in capitals.
#[derive(Debug, Deserialize)]
struct Config {
    /// Where to listen.
    #[serde(default = "default_addr")]
    gateway_addr: String,
    /// The internal booking service.
    #[serde(default = "default_booking_url")]
    booking_url: String,
    /// Longest time a unary call to booking may take, in milliseconds.
    #[serde(default = "default_deadline_ms")]
    booking_deadline_ms: u64,
}

fn default_addr() -> String {
    "0.0.0.0:8080".into()
}

fn default_booking_url() -> String {
    "http://127.0.0.1:50051".into()
}

const fn default_deadline_ms() -> u64 {
    2_000
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if std::env::args().any(|arg| arg == "--version") {
        println!("{}", taquilla_domain::version());
        return Ok(());
    }
    let config: Config = config::from_env()?;
    probe::exit_if_health_check(&config.gateway_addr).await;
    let telemetry = telemetry::init("gateway")?;
    let metrics = prometheus::install()?;
    tracing::info!(?config, "gateway starting");

    // `connect_lazy`: the gateway starts even if booking is still starting;
    // the connection is made, and remade, on demand.
    let channel = Endpoint::from_shared(config.booking_url.clone())
        .with_context(|| format!("invalid BOOKING_URL {}", config.booking_url))?
        .connect_timeout(Duration::from_secs(2))
        .connect_lazy();
    let state = AppState {
        booking: BookingClient::new(channel),
        deadline: Duration::from_millis(config.booking_deadline_ms),
    };
    // No database and no bus: ready as soon as it listens. Whether booking
    // answers is booking's own readiness, not the gateway's.
    let checks = Checks {
        metrics: Some(metrics),
        ..Checks::default()
    };
    let app = app(state)
        .merge(admin::routes(checks))
        .layer(middleware::from_fn(prometheus::track));

    let listener = TcpListener::bind(&config.gateway_addr)
        .await
        .with_context(|| format!("cannot listen on {}", config.gateway_addr))?;
    tracing::info!(addr = %listener.local_addr()?, "gateway listening");
    // SIGTERM too, not only Ctrl+C: it is what `docker stop` sends.
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("server error")?;
    tracing::info!("gateway stopped");
    telemetry.shutdown();
    Ok(())
}
