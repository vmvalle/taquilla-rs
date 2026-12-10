//! The sale saga end to end, with the four consumers and an in-process bus.
//!
//! ```text
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//!     cargo test -p taquilla-saga-tests --test saga -- --ignored
//! ```

use chrono::TimeDelta;
use sqlx::PgPool;
use taquilla_booking::BookingRequest;
use taquilla_booking::expiration::release_expired;
use taquilla_domain::clock::Clock;
use taquilla_domain::{BookingId, SessionId};
use taquilla_events::consumer::{Outcome, RetryPolicy, Verdict};
use taquilla_events::{DomainEvent, Envelope};
use taquilla_saga_tests::{Saga, Table, notices, rows, session, status, violations};
use uuid::Uuid;

async fn sold(pool: &PgPool, session: SessionId) -> i32 {
    sqlx::query_scalar("select sold from inventory where session_id = $1")
        .bind(session.as_uuid())
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn reserve(saga: &Saga, session: SessionId, quantity: u32) -> BookingId {
    let request = BookingRequest {
        session,
        quantity,
        idempotency_key: Uuid::new_v4().to_string(),
        correlation_id: Some("saga-test".into()),
    };
    saga.store()
        .reserve(&request, saga.clock.now())
        .await
        .unwrap()
        .id
}

async fn charge_status(pool: &PgPool, booking: BookingId) -> String {
    sqlx::query_scalar("select status from charges where booking_id = $1")
        .bind(booking.as_uuid())
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn a_paid_booking_ends_with_its_tickets(pool: PgPool) {
    let saga = Saga::new(pool.clone());
    let session = session(&pool, 10).await;
    let booking = reserve(&saga, session, 2).await;

    // The catalog's ShowPublished was delivered by `session`; now the saga:
    // SeatsReserved → PaymentConfirmed → BookingPaid → TicketIssued.
    assert_eq!(saga.settle().await, 4);

    assert_eq!(status(&pool, booking).await, "issued");
    assert_eq!(charge_status(&pool, booking).await, "confirmed");
    assert_eq!(rows(&pool, Table::Tickets, booking).await, 2);
    assert_eq!(notices(&pool, booking).await, ["tickets_ready"]);
    assert_eq!(sold(&pool, session).await, 2);
    assert_eq!(violations(&pool).await, Vec::<String>::new());
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn the_same_event_five_times_charges_once_and_issues_once(pool: PgPool) {
    let saga = Saga::new(pool.clone());
    let session = session(&pool, 10).await;
    let booking = reserve(&saga, session, 3).await;
    saga.settle().await;

    let delivered = saga.delivered.lock().unwrap().clone();
    for _ in 0..5 {
        for envelope in &delivered {
            for (consumer, result) in saga.deliver(envelope).await {
                assert_eq!(result.unwrap(), Outcome::Duplicate, "{consumer}");
            }
        }
    }
    // The relay republished `SeatsReserved` after the deduplication window:
    // a new event id, the same booking. The charge row stops it.
    let seats = delivered
        .iter()
        .find(|envelope| matches!(envelope.data, DomainEvent::SeatsReserved { .. }))
        .unwrap();
    let republished = Envelope::new(seats.data.clone(), None, saga.clock.now());
    for (_, result) in saga.deliver(&republished).await {
        assert_eq!(result.unwrap(), Outcome::Applied);
    }
    assert_eq!(saga.settle().await, 0, "nothing new to announce");

    assert_eq!(saga.gateway.charges(booking), 1);
    assert_eq!(rows(&pool, Table::Charges, booking).await, 1);
    assert_eq!(rows(&pool, Table::Tickets, booking).await, 3);
    assert_eq!(notices(&pool, booking).await, ["tickets_ready"]);
    assert_eq!(violations(&pool).await, Vec::<String>::new());
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn a_rejected_payment_gives_the_places_back(pool: PgPool) {
    let saga = Saga::new(pool.clone());
    let session = session(&pool, 10).await;
    let kept = reserve(&saga, session, 1).await;
    let rejected = reserve(&saga, session, 4).await;
    saga.gateway.reject(rejected);
    assert_eq!(sold(&pool, session).await, 5);

    saga.settle().await;

    // Compensation: cancelled, and the 4 places are back.
    assert_eq!(status(&pool, rejected).await, "cancelled");
    assert_eq!(charge_status(&pool, rejected).await, "rejected");
    assert_eq!(sold(&pool, session).await, 1);
    assert_eq!(rows(&pool, Table::Tickets, rejected).await, 0);
    assert_eq!(notices(&pool, rejected).await, ["booking_cancelled"]);
    let message: String =
        sqlx::query_scalar("select message from notifications where booking_id = $1")
            .bind(rejected.as_uuid())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(message.contains("payment rejected"), "{message}");
    assert_eq!(status(&pool, kept).await, "issued");

    // Compensating again gives nothing back twice.
    let rejection = saga
        .delivered
        .lock()
        .unwrap()
        .iter()
        .find(|envelope| matches!(envelope.data, DomainEvent::PaymentRejected { .. }))
        .cloned()
        .unwrap();
    let again = Envelope::new(rejection.data, None, saga.clock.now());
    saga.deliver(&again).await;
    assert_eq!(sold(&pool, session).await, 1);
    assert_eq!(violations(&pool).await, Vec::<String>::new());
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn a_late_payment_is_refunded_and_the_booking_stays_expired(pool: PgPool) {
    let saga = Saga::new(pool.clone());
    let session = session(&pool, 10).await;
    let booking = reserve(&saga, session, 2).await;

    // Payments was down: the hold ends before the charge is made.
    saga.clock.advance(TimeDelta::minutes(11));
    let released = release_expired(&pool, saga.clock.now(), 100).await.unwrap();
    assert_eq!(released.bookings, 1);

    // Payments comes back and charges; booking can only ask for a refund.
    saga.settle().await;

    assert_eq!(status(&pool, booking).await, "expired");
    assert_eq!(charge_status(&pool, booking).await, "refunded");
    assert_eq!(saga.gateway.charges(booking), 1);
    assert_eq!(rows(&pool, Table::Tickets, booking).await, 0);
    assert_eq!(sold(&pool, session).await, 0);
    let mut kinds = notices(&pool, booking).await;
    kinds.sort();
    assert_eq!(kinds, ["booking_expired", "payment_refunded"]);
    assert_eq!(violations(&pool).await, Vec::<String>::new());
}

/// `PaymentRejected` arrives before the booking it refers to is visible:
/// the consumer fails, records nothing, and the retry succeeds.
#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn an_event_that_overtakes_its_booking_is_retried(pool: PgPool) {
    let saga = Saga::new(pool.clone());
    let session = session(&pool, 10).await;
    let booking = BookingId::from(Uuid::new_v4());

    // The booking is being written by a transaction that has not committed.
    let mut writing = pool.begin().await.unwrap();
    sqlx::query(
        "insert into bookings (id, session_id, quantity, status, total_cents, expires_at)
         values ($1, $2, 3, 'pending', 2700, $3)",
    )
    .bind(booking.as_uuid())
    .bind(session.as_uuid())
    .bind(saga.clock.now() + TimeDelta::minutes(10))
    .execute(&mut *writing)
    .await
    .unwrap();
    sqlx::query("update inventory set sold = sold + 3 where session_id = $1")
        .bind(session.as_uuid())
        .execute(&mut *writing)
        .await
        .unwrap();

    let rejection = Envelope::new(
        DomainEvent::PaymentRejected {
            booking_id: booking,
            reason: "card declined".into(),
        },
        None,
        saga.clock.now(),
    );
    let early = saga.deliver(&rejection).await;
    let (consumer, result) = &early[0];
    assert_eq!(*consumer, "booking");
    let error = result.as_ref().unwrap_err().to_string();
    // The consumer loop would answer with a delayed `nak`, not lose it.
    assert!(matches!(
        RetryPolicy::default().verdict(&Err(error), 1),
        Verdict::Retry(_)
    ));

    writing.commit().await.unwrap();
    let retried = saga.deliver(&rejection).await;
    assert_eq!(retried[0].1.as_ref().unwrap(), &Outcome::Applied);
    assert_eq!(status(&pool, booking).await, "cancelled");
    assert_eq!(sold(&pool, session).await, 0);
}

/// Many buyers, some rejected, some too late: when the dust settles every
/// booking is in a final state and the invariants hold.
#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn every_booking_converges_and_the_invariants_hold(pool: PgPool) {
    let saga = Saga::new(pool.clone());
    let sessions = [session(&pool, 12).await, session(&pool, 20).await];
    let mut bookings = Vec::new();
    for n in 0..16_u32 {
        let session = sessions[(n % 2) as usize];
        let quantity = n % 3 + 1;
        let request = BookingRequest {
            session,
            quantity,
            idempotency_key: format!("buyer-{n}"),
            correlation_id: None,
        };
        // Some do not fit: that is fine, they are refused up front.
        if let Ok(reservation) = saga.store().reserve(&request, saga.clock.now()).await {
            if n % 5 == 0 {
                saga.gateway.reject(reservation.id);
            }
            bookings.push(reservation.id);
        }
        if n == 7 {
            // The first half wait too long for payments.
            saga.clock.advance(TimeDelta::minutes(11));
            release_expired(&pool, saga.clock.now(), 100).await.unwrap();
        }
    }
    saga.settle().await;

    let open: i64 =
        sqlx::query_scalar("select count(*) from bookings where status in ('pending', 'paid')")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(open, 0, "every booking reached a final state");
    let statuses: Vec<String> =
        sqlx::query_scalar("select distinct status from bookings order by status")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(statuses, ["cancelled", "expired", "issued"]);
    assert_eq!(violations(&pool).await, Vec::<String>::new());
    assert_eq!(
        saga.gateway.total_charges(),
        u32::try_from(bookings.len()).unwrap()
    );
}
