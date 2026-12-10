//! Every change of a booking writes its event to the outbox, in the same
//! transaction.
//!
//! ```text
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//!     cargo test -p taquilla-booking --test events -- --ignored
//! ```

mod common;

use chrono::TimeDelta;
use common::{now, session};
use sqlx::PgPool;
use sqlx::types::Json;
use taquilla_booking::expiration::release_expired;
use taquilla_booking::{BookingConfig, BookingRequest, BookingStore};
use taquilla_domain::show::ShowKind;
use taquilla_events::{DomainEvent, Envelope};

/// The booking events in the outbox, oldest first.
async fn events(pool: &PgPool) -> Vec<Envelope<DomainEvent>> {
    sqlx::query_scalar::<_, Json<Envelope<DomainEvent>>>(
        "select payload from outbox where subject like 'taquilla.booking.%' order by seq",
    )
    .fetch_all(pool)
    .await
    .unwrap()
    .into_iter()
    .map(|Json(envelope)| envelope)
    .collect()
}

#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn each_booking_change_writes_its_event(pool: PgPool) {
    let session = session(&pool, ShowKind::Cinema, 10, 2_500).await;
    let store = BookingStore::new(pool.clone(), BookingConfig::default());
    let book = |quantity, key: &str| BookingRequest {
        session,
        quantity,
        idempotency_key: key.into(),
        correlation_id: Some(format!("corr-{key}")),
    };

    let first = store.reserve(&book(2, "a"), now()).await.unwrap();
    // A retry and a failed booking write nothing.
    store.reserve(&book(2, "a"), now()).await.unwrap();
    assert!(store.reserve(&book(20, "too-many"), now()).await.is_err());
    let second = store.reserve(&book(3, "b"), now()).await.unwrap();

    let reserved = events(&pool).await;
    assert_eq!(reserved.len(), 2);
    assert_eq!(
        reserved[0].data,
        DomainEvent::SeatsReserved {
            booking_id: first.id,
            session_id: session,
            quantity: 2,
            amount_cents: first.total.cents(),
            expires_at: Some(first.expires_at),
        }
    );
    assert_eq!(reserved[0].correlation_id.as_deref(), Some("corr-a"));

    store
        .cancel(first.id, now(), Some("corr-cancel".into()))
        .await
        .unwrap();
    release_expired(&pool, now() + TimeDelta::minutes(11), 100)
        .await
        .unwrap();

    let all = events(&pool).await;
    let tail: Vec<_> = all[2..].iter().map(|event| &event.data).collect();
    assert_eq!(
        tail,
        [
            &DomainEvent::BookingCancelled {
                booking_id: first.id,
                reason: None,
            },
            &DomainEvent::BookingExpired {
                booking_id: second.id
            },
        ]
    );
    assert_eq!(all[2].correlation_id.as_deref(), Some("corr-cancel"));
}

#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn a_rejected_cancellation_writes_no_event(pool: PgPool) {
    let session = session(&pool, ShowKind::Cinema, 10, 2_500).await;
    let store = BookingStore::new(pool.clone(), BookingConfig::default());
    let request = BookingRequest {
        session,
        quantity: 1,
        idempotency_key: "once".into(),
        correlation_id: None,
    };
    let booking = store.reserve(&request, now()).await.unwrap();
    store.cancel(booking.id, now(), None).await.unwrap();
    // Cancelling twice is an invalid transition: rolled back, no event.
    assert!(store.cancel(booking.id, now(), None).await.is_err());
    assert_eq!(events(&pool).await.len(), 2);
}
