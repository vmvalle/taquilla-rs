//! A handler that asks for it gets several events at once, and never more
//! than it asked for.
//!
//! ```text
//! docker compose up -d postgres nats
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//! NATS_URL=nats://localhost:4222 \
//!     cargo test -p taquilla-events --test concurrency -- --ignored
//! ```
//!
//! One test only, for the same reason as `nats.rs`: it empties the shared
//! stream first.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use chrono::Utc;
use sqlx::{PgConnection, PgPool};
use taquilla_domain::BookingId;
use taquilla_events::bus::{JetStreamPublisher, durable_consumer, ensure_stream};
use taquilla_events::consumer::{Handler, HandlerError, RetryPolicy, run};
use taquilla_events::outbox::{enqueue, publish_pending};
use taquilla_events::{DomainEvent, Envelope};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const CONSUMER: &str = "concurrency-test";
const LIMIT: usize = 4;
const EVENTS: usize = 12;

/// Waits like a call to a slow service, and notes how many events were
/// being handled at the same time.
#[derive(Debug, Default)]
struct Slow {
    in_flight: AtomicUsize,
    peak: AtomicUsize,
    done: AtomicUsize,
}

impl Handler for Slow {
    async fn handle(
        &self,
        _tx: &mut PgConnection,
        _envelope: &Envelope<DomainEvent>,
    ) -> Result<(), HandlerError> {
        let now = self.in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(now, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(100)).await;
        self.in_flight.fetch_sub(1, Ordering::SeqCst);
        self.done.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn concurrency(&self) -> usize {
        LIMIT
    }
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL and NATS"]
async fn a_slow_handler_takes_several_events_at_once_up_to_its_limit(pool: PgPool) {
    let url = std::env::var("NATS_URL").unwrap_or_else(|_| "nats://localhost:4222".into());
    let js = async_nats::jetstream::new(async_nats::connect(&url).await.unwrap());
    ensure_stream(&js).await.unwrap().purge().await.unwrap();

    let events: Vec<_> = (0..EVENTS)
        .map(|_| {
            let booking_id = BookingId::from(Uuid::new_v4());
            Envelope::new(DomainEvent::BookingExpired { booking_id }, None, Utc::now())
        })
        .collect();
    let mut tx = pool.begin().await.unwrap();
    enqueue(&mut tx, &events).await.unwrap();
    tx.commit().await.unwrap();
    let publisher = JetStreamPublisher::new(js.clone());
    assert_eq!(
        publish_pending(&pool, &publisher, 100).await.unwrap(),
        EVENTS
    );

    let handler = Arc::new(Slow::default());
    let consumer = durable_consumer(&js, CONSUMER, &["taquilla.booking.>"])
        .await
        .unwrap();
    let token = CancellationToken::new();
    let worker = tokio::spawn({
        let (js, pool, handler, token) = (js.clone(), pool.clone(), handler.clone(), token.clone());
        async move {
            let policy = RetryPolicy::default();
            run(&js, consumer, CONSUMER, &pool, &*handler, policy, token).await
        }
    });

    tokio::time::timeout(Duration::from_secs(10), async {
        while handler.done.load(Ordering::SeqCst) < EVENTS {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("every event handled");
    // Exactly the limit: with 12 events waiting, the consumer fills every
    // slot, and never opens one more.
    assert_eq!(handler.peak.load(Ordering::SeqCst), LIMIT);

    token.cancel();
    worker.await.unwrap().unwrap();
    js.delete_consumer_from_stream(CONSUMER, taquilla_events::bus::STREAM)
        .await
        .unwrap();
}
