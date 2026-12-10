//! The charge queue under load, with Tokio's clock paused.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use taquilla_domain::{BookingId, Money};
use taquilla_payments::gateway::{Payment, PaymentError, PaymentGateway, SimulatedGateway};
use taquilla_payments::queue::{ChargeRequest, QueueConfig, Summary, process_charges};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

/// A test double that records how many charges run at the same time.
#[derive(Debug, Default)]
struct CountingGateway {
    in_flight: AtomicUsize,
    max_in_flight: AtomicUsize,
    delay: Duration,
}

impl PaymentGateway for CountingGateway {
    async fn charge(&self, booking: BookingId, amount: Money) -> Result<Payment, PaymentError> {
        let now = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        self.max_in_flight.fetch_max(now, Ordering::SeqCst);
        tokio::time::sleep(self.delay).await;
        self.in_flight.fetch_sub(1, Ordering::SeqCst);
        Ok(Payment { booking, amount })
    }
}

fn request(n: u128) -> ChargeRequest {
    ChargeRequest {
        booking: BookingId::from(Uuid::from_u128(n)),
        amount: Money::from_cents(1_000),
    }
}

#[tokio::test(start_paused = true)]
async fn a_thousand_charges_never_more_than_fifty_in_flight() {
    let gateway = Arc::new(CountingGateway {
        delay: Duration::from_millis(10),
        ..CountingGateway::default()
    });
    let (tx, rx) = mpsc::channel(64);
    let queue = tokio::spawn(process_charges(
        rx,
        Arc::clone(&gateway),
        QueueConfig::default(),
        CancellationToken::new(),
    ));

    for n in 1..=1_000 {
        tx.send(request(n)).await.unwrap();
    }
    drop(tx); // closing the channel ends the queue once it drains

    let summary = queue.await.unwrap();
    assert_eq!(summary.paid, 1_000);
    assert_eq!(
        gateway.max_in_flight.load(Ordering::SeqCst),
        50,
        "limit reached, never exceeded"
    );
    assert_eq!(gateway.in_flight.load(Ordering::SeqCst), 0);
}

#[tokio::test(start_paused = true)]
async fn the_simulated_gateway_mixes_outcomes() {
    let (tx, rx) = mpsc::channel(128);
    let config = QueueConfig {
        max_in_flight: 50,
        timeout: Duration::from_millis(300), // latencies go up to 399 ms
    };
    let queue = tokio::spawn(process_charges(
        rx,
        Arc::new(SimulatedGateway),
        config,
        CancellationToken::new(),
    ));
    for n in 1..=100 {
        tx.send(request(n)).await.unwrap();
    }
    drop(tx);
    let summary = queue.await.unwrap();

    // Multiples of 10 are rejected. Latency is 50 + n % 350 ms, at most
    // 150 ms for ids up to 100, well within the deadline.
    assert_eq!(
        summary,
        Summary {
            paid: 90,
            rejected: 10,
            ..Summary::default()
        }
    );
}

#[tokio::test(start_paused = true)]
async fn slow_charges_time_out() {
    let (tx, rx) = mpsc::channel(8);
    let config = QueueConfig {
        max_in_flight: 4,
        timeout: Duration::from_millis(300),
    };
    let queue = tokio::spawn(process_charges(
        rx,
        Arc::new(SimulatedGateway),
        config,
        CancellationToken::new(),
    ));
    // Latencies: 151, 349, 351 and 399 ms against a 300 ms deadline.
    for n in [101, 299, 301, 349] {
        tx.send(request(n)).await.unwrap();
    }
    drop(tx);
    let summary = queue.await.unwrap();
    assert_eq!((summary.paid, summary.timed_out), (1, 3));
}

#[tokio::test(start_paused = true)]
async fn shutdown_waits_for_charges_in_flight() {
    let gateway = Arc::new(CountingGateway {
        delay: Duration::from_secs(1),
        ..CountingGateway::default()
    });
    let (tx, rx) = mpsc::channel(100);
    let shutdown = CancellationToken::new();
    let config = QueueConfig {
        max_in_flight: 10,
        timeout: Duration::from_secs(5),
    };
    let queue = tokio::spawn(process_charges(
        rx,
        Arc::clone(&gateway),
        config,
        shutdown.clone(),
    ));

    for n in 1..=100 {
        tx.send(request(n)).await.unwrap();
    }
    // Let the first ten start, then ask the queue to stop.
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(gateway.in_flight.load(Ordering::SeqCst), 10);
    shutdown.cancel();

    let summary = queue.await.unwrap();
    assert_eq!(summary.paid, 10, "the ten in flight finished");
    assert_eq!(summary.not_started, 90, "the rest stayed in the channel");
    assert!(
        tx.send(request(101)).await.is_err(),
        "the queue no longer accepts work"
    );
}
