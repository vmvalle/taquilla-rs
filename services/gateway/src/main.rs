//! Public REST gateway on `GATEWAY_ADDR` (default `0.0.0.0:8080`), in front
//! of the booking service at `BOOKING_URL` (default `http://127.0.0.1:50051`).

use std::time::Duration;

use anyhow::Context;
use taquilla_gateway::{AppState, app};
use taquilla_proto::booking::v1::booking_client::BookingClient;
use tokio::net::TcpListener;
use tonic::transport::Endpoint;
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

    let addr = std::env::var("GATEWAY_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into());
    let booking_url =
        std::env::var("BOOKING_URL").unwrap_or_else(|_| "http://127.0.0.1:50051".into());

    // `connect_lazy`: the gateway starts even if booking is still starting;
    // the connection is made, and remade, on demand.
    let channel = Endpoint::from_shared(booking_url.clone())
        .with_context(|| format!("invalid BOOKING_URL {booking_url}"))?
        .connect_timeout(Duration::from_secs(2))
        .connect_lazy();
    let state = AppState {
        booking: BookingClient::new(channel),
        deadline: Duration::from_secs(2),
    };

    let listener = TcpListener::bind(&addr)
        .await
        .with_context(|| format!("cannot listen on {addr}"))?;
    tracing::info!(addr = %listener.local_addr()?, booking_url, "gateway listening");
    axum::serve(listener, app(state))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .context("server error")?;
    Ok(())
}
