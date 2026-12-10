//! Booking service: gRPC on `BOOKING_ADDR` (default `0.0.0.0:50051`), plus
//! the expiration job.
//!
//! ```text
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla cargo run -p taquilla-booking
//! # plus NATS_URL=nats://localhost:4222 to relay the outbox to the bus
//! cargo run -p taquilla-booking -- --health   # exit code 0 if the service is serving
//! grpcurl -plaintext localhost:50051 list     # thanks to gRPC reflection
//! ```

use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use serde::Deserialize;
use taquilla_booking::expiration::expiration_loop;
use taquilla_booking::{
    AvailabilityFeed, BookingConfig, BookingHandler, BookingService, BookingStore, MIGRATOR, saga,
};
use taquilla_domain::clock::SystemClock;
use taquilla_events::bus;
use taquilla_proto::booking::v1::booking_server::BookingServer;
use taquilla_service::admin::{self, Checks};
use taquilla_service::{Secret, config, prometheus, shutdown_signal, telemetry};
use tokio_util::sync::CancellationToken;
use tonic::transport::Server;
use tower_http::trace::{DefaultOnResponse, TraceLayer};
use tracing::Level;

/// Name under which the health service reports this service.
const SERVICE_NAME: &str = "taquilla.booking.v1.Booking";

/// Settings, from environment variables of the same name in capitals.
#[derive(Debug, Deserialize)]
struct Config {
    /// PostgreSQL.
    database_url: Secret,
    /// Where gRPC listens.
    #[serde(default = "default_addr")]
    booking_addr: String,
    /// `atomic`, `pessimistic` or `optimistic` (chapter 12).
    #[serde(default)]
    booking_strategy: Option<String>,
    /// NATS; without it the events wait in the outbox and no saga runs.
    nats_url: Option<String>,
    /// `/health`, `/ready` and `/metrics`.
    #[serde(default = "default_admin_addr")]
    admin_addr: String,
}

fn default_addr() -> String {
    "0.0.0.0:50051".into()
}

fn default_admin_addr() -> String {
    "0.0.0.0:9091".into()
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--version") {
        println!("{}", taquilla_domain::version());
        return Ok(());
    }
    let config: Config = config::from_env()?;
    if args.iter().any(|arg| arg == "--health") {
        return health_check(&config.booking_addr).await;
    }
    let telemetry = telemetry::init("booking")?;
    let metrics = prometheus::install()?;
    tracing::info!(?config, "booking starting");

    let booking_config = BookingConfig {
        strategy: match &config.booking_strategy {
            Some(name) => name.parse()?,
            None => taquilla_booking::Strategy::default(),
        },
        ..BookingConfig::default()
    };
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(10)
        .acquire_timeout(Duration::from_secs(3))
        // SQLx already pings each connection on release (chapter 17).
        .test_before_acquire(false)
        .connect(config.database_url.expose())
        .await
        .context("cannot connect to PostgreSQL")?;
    MIGRATOR
        .run(&pool)
        .await
        .context("cannot apply the migrations")?;

    let clock = Arc::new(SystemClock);
    let feed = AvailabilityFeed::default();
    let token = CancellationToken::new();
    // The bus is optional: without NATS_URL the service still sells, and
    // its events wait in the outbox.
    let nats = bus::connect_optional(config.nats_url.as_deref())
        .await
        .map_err(|error| anyhow::anyhow!("cannot connect to NATS: {error}"))?;
    let checks = Checks {
        postgres: Some(pool.clone()),
        nats: nats.as_ref().map(async_nats::jetstream::Context::client),
        metrics: Some(metrics),
    };
    let mut background =
        vec![admin::serve(&config.admin_addr, checks, token.clone().cancelled_owned()).await?];
    if let Some(js) = nats {
        background.push(bus::spawn_relay(pool.clone(), js.clone(), token.clone()));
        let handler = BookingHandler::new(clock.clone());
        background.push(
            bus::spawn_consumer(
                js,
                saga::CONSUMER,
                &saga::SUBJECTS,
                pool.clone(),
                handler,
                token.clone(),
            )
            .await
            .map_err(|error| anyhow::anyhow!("cannot start the consumer: {error}"))?,
        );
    }
    background.push(tokio::spawn({
        let (pool, clock, feed, token) = (pool.clone(), clock.clone(), feed.clone(), token.clone());
        async move {
            // It logs its own total when it stops.
            expiration_loop(pool, clock, Duration::from_secs(5), feed, token).await;
        }
    }));

    // Standard gRPC health checking (`grpc.health.v1`), which load
    // balancers and `grpc_health_probe` understand.
    let (health, health_service) = tonic_health::server::health_reporter();
    health.set_serving::<BookingServer<BookingService>>().await;
    let reflection = tonic_reflection::server::Builder::configure()
        .register_encoded_file_descriptor_set(taquilla_proto::FILE_DESCRIPTOR_SET)
        .build_v1()?;

    let service = BookingService::new(BookingStore::new(pool, booking_config), feed, clock);
    let addr = config
        .booking_addr
        .parse()
        .with_context(|| format!("invalid BOOKING_ADDR {}", config.booking_addr))?;
    tracing::info!(%addr, strategy = %booking_config.strategy, "booking listening");

    Server::builder()
        // gRPC metadata travels as HTTP/2 headers, so the same span as in
        // the REST services can show the gateway's correlation id.
        .layer(TraceLayer::new_for_grpc().on_response(DefaultOnResponse::new().level(Level::INFO)).make_span_with(|request: &tonic::codegen::http::Request<_>| {
            let correlation_id = request
                .headers()
                .get("x-correlation-id")
                .and_then(|value| value.to_str().ok())
                .unwrap_or("-");
            tracing::info_span!("grpc", path = %request.uri().path(), correlation_id = %correlation_id)
        }))
        .add_service(health_service)
        .add_service(reflection)
        .add_service(BookingServer::new(service))
        .serve_with_shutdown(addr, shutdown_signal())
        .await
        .context("gRPC server error")?;

    token.cancel();
    for task in background {
        task.await.context("a background task panicked")?;
    }
    tracing::info!("booking stopped");
    telemetry.shutdown();
    Ok(())
}

/// Asks the running service for its health, like a container health check.
async fn health_check(addr: &str) -> anyhow::Result<()> {
    use tonic_health::pb::HealthCheckRequest;
    use tonic_health::pb::health_check_response::ServingStatus;
    use tonic_health::pb::health_client::HealthClient;

    let port = addr.rsplit(':').next().unwrap_or("50051");
    let channel = tonic::transport::Channel::from_shared(format!("http://127.0.0.1:{port}"))?
        .connect()
        .await?;
    let mut client = HealthClient::new(channel);
    let response = client
        .check(HealthCheckRequest {
            service: SERVICE_NAME.into(),
        })
        .await?;
    anyhow::ensure!(
        response.into_inner().status() == ServingStatus::Serving,
        "{SERVICE_NAME} is not serving"
    );
    println!("SERVING");
    Ok(())
}
