//! The outbox, the relay and idempotent consumers against PostgreSQL.
//!
//! ```text
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//!     cargo test -p taquilla-events --test outbox -- --ignored
//! ```

use std::future::{Future, ready};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use chrono::Utc;
use sqlx::{PgConnection, PgPool};
use taquilla_domain::BookingId;
use taquilla_events::consumer::{Handler, HandlerError, Outcome, ProcessError, process};
use taquilla_events::outbox::{
    Outgoing, PublishError, Publisher, RelayError, enqueue, publish_pending,
};
use taquilla_events::{DomainEvent, Envelope};
use uuid::Uuid;

fn expired() -> Envelope<DomainEvent> {
    let booking_id = BookingId::from(Uuid::new_v4());
    Envelope::new(DomainEvent::BookingExpired { booking_id }, None, Utc::now())
}

async fn pending(pool: &PgPool) -> i64 {
    sqlx::query_scalar("select count(*) from outbox where published_at is null")
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn store(pool: &PgPool, events: &[Envelope<DomainEvent>]) {
    let mut tx = pool.begin().await.unwrap();
    enqueue(&mut tx, events).await.unwrap();
    tx.commit().await.unwrap();
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn a_rolled_back_transaction_leaves_no_event(pool: PgPool) {
    let mut tx = pool.begin().await.unwrap();
    enqueue(&mut tx, &[expired()]).await.unwrap();
    // Dropped without `commit`: rolled back, like a failed booking.
    drop(tx);
    assert_eq!(pending(&pool).await, 0);

    store(&pool, &[expired(), expired()]).await;
    assert_eq!(pending(&pool).await, 2);
}

/// A bus that accepts `budget` messages and then fails, and remembers what
/// it accepted.
#[derive(Debug, Default)]
struct FakeBus {
    budget: AtomicUsize,
    received: Mutex<Vec<Uuid>>,
}

impl FakeBus {
    fn accept(&self, messages: usize) {
        self.budget.store(messages, Ordering::SeqCst);
    }

    fn received(&self) -> Vec<Uuid> {
        self.received.lock().unwrap().clone()
    }
}

impl Publisher for FakeBus {
    fn publish(&self, message: Outgoing) -> impl Future<Output = Result<(), PublishError>> + Send {
        let accepted = self
            .budget
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                left.checked_sub(1)
            })
            .is_ok();
        if accepted {
            self.received.lock().unwrap().push(message.id);
        }
        ready(if accepted {
            Ok(())
        } else {
            Err(PublishError("bus down".into()))
        })
    }
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn the_relay_keeps_events_while_the_bus_is_down_and_publishes_them_in_order(pool: PgPool) {
    let events: Vec<_> = (0..5).map(|_| expired()).collect();
    // Two transactions, so the order spans commits too.
    store(&pool, &events[..3]).await;
    store(&pool, &events[3..]).await;
    let ids: Vec<Uuid> = events.iter().map(|event| event.id).collect();
    let bus = FakeBus::default();

    // Down: nothing is lost, everything stays pending.
    let error = publish_pending(&pool, &bus, 100).await.unwrap_err();
    assert!(matches!(error, RelayError::Publish(_)));
    assert_eq!(pending(&pool).await, 5);

    // Fails half way: the first two are marked, the rest stay, and the
    // pass stops so that no later event overtakes an earlier one.
    bus.accept(2);
    assert!(publish_pending(&pool, &bus, 100).await.is_err());
    assert_eq!(pending(&pool).await, 3);

    // Back up: the rest, in order. Batches of 2 need two passes.
    bus.accept(usize::MAX);
    assert_eq!(publish_pending(&pool, &bus, 2).await.unwrap(), 2);
    assert_eq!(publish_pending(&pool, &bus, 2).await.unwrap(), 1);
    assert_eq!(publish_pending(&pool, &bus, 2).await.unwrap(), 0);
    assert_eq!(pending(&pool).await, 0);
    assert_eq!(bus.received(), ids);
}

/// Reacts to an event by writing another one to the outbox, inside the
/// consumer's transaction: a real effect that a rollback must undo.
#[derive(Debug, Default)]
struct Reemit {
    fail: AtomicBool,
}

impl Handler for Reemit {
    async fn handle(
        &self,
        tx: &mut PgConnection,
        envelope: &Envelope<DomainEvent>,
    ) -> Result<(), HandlerError> {
        let reaction = DomainEvent::BookingCancelled {
            booking_id: BookingId::from(Uuid::new_v4()),
            reason: None,
        };
        let correlation_id = envelope.correlation_id.clone();
        enqueue(tx, &[Envelope::new(reaction, correlation_id, Utc::now())]).await?;
        if self.fail.load(Ordering::SeqCst) {
            return Err("payment provider down".into());
        }
        Ok(())
    }
}

async fn processed(pool: &PgPool) -> i64 {
    sqlx::query_scalar("select count(*) from processed_events")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn a_duplicate_event_is_applied_once_per_consumer(pool: PgPool) {
    let handler = Reemit::default();
    let event = expired();

    let first = process(&pool, "tickets", &event, &handler).await.unwrap();
    let again = process(&pool, "tickets", &event, &handler).await.unwrap();
    assert_eq!((first, again), (Outcome::Applied, Outcome::Duplicate));
    assert_eq!(pending(&pool).await, 1, "the effect happened once");

    // Each consumer keeps its own record.
    let other = process(&pool, "notifications", &event, &handler)
        .await
        .unwrap();
    assert_eq!(other, Outcome::Applied);
    assert_eq!(processed(&pool).await, 2);
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn a_failed_handler_records_nothing_so_the_retry_runs_it_again(pool: PgPool) {
    let handler = Reemit::default();
    handler.fail.store(true, Ordering::SeqCst);
    let event = expired();

    let error = process(&pool, "tickets", &event, &handler)
        .await
        .unwrap_err();
    assert!(matches!(error, ProcessError::Handler(_)));
    // Rolled back: neither the effect nor the "processed" mark.
    assert_eq!((pending(&pool).await, processed(&pool).await), (0, 0));

    handler.fail.store(false, Ordering::SeqCst);
    let retry = process(&pool, "tickets", &event, &handler).await.unwrap();
    assert_eq!(retry, Outcome::Applied);
    assert_eq!((pending(&pool).await, processed(&pool).await), (1, 1));
}
