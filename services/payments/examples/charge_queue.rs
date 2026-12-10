//! The charge queue of module 09, as an example (until chapter 15 it was
//! the service binary).
//!
//! Feeds a batch of simulated charges through the bounded queue while the
//! expiration job runs in the background, and shuts down in order on
//! Ctrl+C or when the batch is done.
//!
//! ```text
//! cargo run -p taquilla-payments --example charge_queue
//! RUST_LOG=debug cargo run -p taquilla-payments --example charge_queue
//! ```

use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::TimeDelta;
use taquilla_domain::booking::{Booking, BookingLine};
use taquilla_domain::clock::{Clock, SystemClock};
use taquilla_domain::{BookingId, Money};
use taquilla_payments::expiration::{PendingBookings, expiration_loop};
use taquilla_payments::gateway::SimulatedGateway;
use taquilla_payments::queue::{ChargeRequest, QueueConfig, process_charges};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use tracing_subscriber::EnvFilter;
use uuid::Uuid;

const DEMO_CHARGES: u128 = 200;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let shutdown = CancellationToken::new();
    let clock = Arc::new(SystemClock);

    // Background job: a few bookings that expire while the demo runs.
    let pending: PendingBookings = Arc::new(Mutex::new(demo_pending(clock.now())));
    let expiration_job = tokio::spawn(expiration_loop(
        pending,
        clock,
        Duration::from_millis(250),
        shutdown.clone(),
    ));

    // A bounded channel: if the queue falls behind, `send` waits instead of
    // piling up requests in memory.
    let (requests, inbox) = mpsc::channel(256);
    let mut queue = tokio::spawn(process_charges(
        inbox,
        Arc::new(SimulatedGateway),
        QueueConfig::default(),
        shutdown.clone(),
    ));

    let producer = tokio::spawn(async move {
        for n in 1..=DEMO_CHARGES {
            let request = ChargeRequest {
                booking: BookingId::from(Uuid::from_u128(n)),
                amount: Money::from_cents(4_500),
            };
            if requests.send(request).await.is_err() {
                break; // the queue shut down
            }
        }
        // `requests` is dropped here: the queue sees the channel close.
    });

    // Whichever comes first: the batch finishes or the user presses Ctrl+C.
    let summary = tokio::select! {
        summary = &mut queue => summary,
        () = ctrl_c() => {
            tracing::info!("Ctrl+C received: finishing charges in flight");
            shutdown.cancel();
            queue.await
        }
    };

    shutdown.cancel();
    let expiration = expiration_job.await;
    producer.abort();
    match (summary, expiration) {
        (Ok(summary), Ok(expired)) => {
            tracing::info!(?summary, expired, "payments service stopped");
        }
        (summary, expiration) => {
            tracing::error!(?summary, ?expiration, "a background task failed");
        }
    }
}

/// Resolves when the process receives Ctrl+C. If the signal cannot be
/// installed, it never resolves (the batch still finishes on its own).
async fn ctrl_c() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::warn!(%error, "cannot listen for Ctrl+C");
        std::future::pending::<()>().await;
    }
}

fn demo_pending(now: chrono::DateTime<chrono::Utc>) -> Vec<Booking> {
    (1..=3_u8)
        .map(|n| {
            let lines = vec![BookingLine {
                zone: "floor".into(),
                quantity: 2,
                unit_price: Money::from_cents(4_500),
            }];
            let expires_at = now + TimeDelta::milliseconds(100 * i64::from(n));
            Booking::new(
                BookingId::from(Uuid::from_u128(1_000 + u128::from(n))),
                lines,
                expires_at,
            )
        })
        .collect()
}
