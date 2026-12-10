//! The whole path through a real NATS `JetStream`: outbox, relay, durable
//! consumer, retries and dead-letter queue.
//!
//! ```text
//! docker compose up -d postgres nats
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//! NATS_URL=nats://localhost:4222 \
//!     cargo test -p taquilla-events --test nats -- --ignored
//! ```
//!
//! One test only: it empties the shared stream first, so it must not run
//! next to another test that uses it.

use std::collections::HashSet;
use std::future::{Future, ready};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Utc;
use futures_util::StreamExt;
use sqlx::{PgConnection, PgPool};
use taquilla_domain::BookingId;
use taquilla_events::bus::{DLQ_PREFIX, JetStreamPublisher, durable_consumer, ensure_stream};
use taquilla_events::consumer::{Handler, HandlerError, RetryPolicy, run};
use taquilla_events::outbox::{enqueue, publish_pending};
use taquilla_events::{DomainEvent, Envelope};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

const CONSUMER: &str = "e2e-test";

/// Records the bookings it sees, and always fails for one of them.
#[derive(Debug)]
struct Recorder {
    poison: BookingId,
    seen: Mutex<HashSet<BookingId>>,
}

impl Recorder {
    fn record(&self, envelope: &Envelope<DomainEvent>) -> Result<(), HandlerError> {
        let DomainEvent::BookingExpired { booking_id } = envelope.data else {
            return Ok(());
        };
        if booking_id == self.poison {
            return Err("this booking always fails".into());
        }
        self.seen.lock().unwrap().insert(booking_id);
        Ok(())
    }
}

impl Handler for Recorder {
    fn handle(
        &self,
        _tx: &mut PgConnection,
        envelope: &Envelope<DomainEvent>,
    ) -> impl Future<Output = Result<(), HandlerError>> + Send {
        ready(self.record(envelope))
    }
}

fn expired(booking_id: BookingId) -> Envelope<DomainEvent> {
    Envelope::new(DomainEvent::BookingExpired { booking_id }, None, Utc::now())
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL and NATS"]
async fn events_travel_once_and_bad_ones_end_in_the_dead_letter_queue(pool: PgPool) {
    let url = std::env::var("NATS_URL").unwrap_or_else(|_| "nats://localhost:4222".into());
    let client = async_nats::connect(&url).await.unwrap();
    let js = async_nats::jetstream::new(client.clone());
    let stream = ensure_stream(&js).await.unwrap();
    stream.purge().await.unwrap();
    let mut dlq = client
        .subscribe(format!("{DLQ_PREFIX}.{CONSUMER}"))
        .await
        .unwrap();

    // The poison event goes first: it must not hold back the others.
    let poison = BookingId::from(Uuid::new_v4());
    let good: Vec<BookingId> = (0..3).map(|_| BookingId::from(Uuid::new_v4())).collect();
    let mut events = vec![expired(poison)];
    events.extend(good.iter().map(|&id| expired(id)));
    let mut tx = pool.begin().await.unwrap();
    enqueue(&mut tx, &events).await.unwrap();
    tx.commit().await.unwrap();

    // Relay to JetStream.
    let publisher = JetStreamPublisher::new(js.clone());
    assert_eq!(publish_pending(&pool, &publisher, 100).await.unwrap(), 4);

    // The relay crashed before marking one event: it publishes it again,
    // and JetStream drops the copy because the message id is the same.
    sqlx::query("update outbox set published_at = null where id = $1")
        .bind(events[1].id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(publish_pending(&pool, &publisher, 100).await.unwrap(), 1);
    assert_eq!(stream.get_info().await.unwrap().state.messages, 4);

    // A message nobody can read.
    js.publish("taquilla.booking.booking_expired", "not json".into())
        .await
        .unwrap()
        .await
        .unwrap();

    // Consume.
    let handler = Arc::new(Recorder {
        poison,
        seen: Mutex::default(),
    });
    let consumer = durable_consumer(&js, CONSUMER, &["taquilla.booking.>"])
        .await
        .unwrap();
    let policy = RetryPolicy {
        max_deliveries: 3,
        first_backoff: Duration::from_millis(50),
        max_backoff: Duration::from_millis(200),
    };
    let token = CancellationToken::new();
    let worker = tokio::spawn({
        let (js, pool, handler, token) = (js.clone(), pool.clone(), handler.clone(), token.clone());
        async move { run(&js, consumer, CONSUMER, &pool, &*handler, policy, token).await }
    });

    // Both bad messages reach the dead-letter queue, with the reason.
    let mut reasons = Vec::new();
    for _ in 0..2 {
        let message = tokio::time::timeout(Duration::from_secs(10), dlq.next())
            .await
            .expect("a message in the dead-letter queue")
            .unwrap();
        let headers = message.headers.unwrap();
        reasons.push(headers.get("Taquilla-Dlq-Reason").unwrap().to_string());
    }
    reasons.sort();
    assert!(reasons[0].starts_with("failed 3 times"), "{reasons:?}");
    assert!(reasons[1].starts_with("unreadable message"), "{reasons:?}");

    // The good events were applied, once each.
    let seen = handler.seen.lock().unwrap().clone();
    assert_eq!(seen, good.iter().copied().collect());
    let processed: i64 =
        sqlx::query_scalar("select count(*) from processed_events where consumer = $1")
            .bind(CONSUMER)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(processed, 3);

    token.cancel();
    worker.await.unwrap().unwrap();
    js.delete_consumer_from_stream(CONSUMER, taquilla_events::bus::STREAM)
        .await
        .unwrap();
}
