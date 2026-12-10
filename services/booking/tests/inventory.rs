//! Booking's own inventory: filled from the catalog's `ShowPublished` and
//! protected by the database against overselling.
//!
//! ```text
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//!     cargo test -p taquilla-booking --test inventory -- --ignored
//! ```

mod common;

use std::sync::Arc;

use chrono::TimeDelta;
use common::{now, session};
use sqlx::PgPool;
use sqlx::types::Json;
use taquilla_booking::{BookingConfig, BookingHandler, BookingRequest, BookingStore, inventory};
use taquilla_catalog::PgRepository;
use taquilla_catalog::repository::CatalogRepository;
use taquilla_domain::clock::ManualClock;
use taquilla_domain::show::{Capacity, Session, Show, ShowKind};
use taquilla_domain::{BookingError, Money, SessionId, ShowId};
use taquilla_events::consumer::Handler;
use taquilla_events::{DomainEvent, Envelope, PublishedSession};
use uuid::Uuid;

fn show(sessions: &[(SessionId, u32)]) -> Show {
    Show {
        id: ShowId::from(Uuid::new_v4()),
        title: "Inventario".into(),
        kind: ShowKind::Concert,
        city: "Madrid".into(),
        venue: "Sala Galileo".into(),
        description: None,
        sessions: sessions
            .iter()
            .map(|&(id, capacity)| Session {
                id,
                starts_at: now() + TimeDelta::days(10),
                price: Money::from_cents(3_000),
                capacity: Capacity::General { capacity },
            })
            .collect(),
    }
}

async fn stock_row(pool: &PgPool, session: SessionId) -> Option<(String, i32, i32, i64)> {
    sqlx::query_as("select kind, capacity, sold, price_cents from inventory where session_id = $1")
        .bind(session.as_uuid())
        .fetch_optional(pool)
        .await
        .unwrap()
}

fn request(session: SessionId, quantity: u32) -> BookingRequest {
    BookingRequest {
        session,
        quantity,
        idempotency_key: Uuid::new_v4().to_string(),
        correlation_id: None,
    }
}

/// The real path: the catalog writes `ShowPublished` to its outbox, and
/// booking's consumer stocks every session from it.
#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn a_published_show_is_stocked_from_its_event(pool: PgPool) {
    let (a, b) = (
        SessionId::from(Uuid::new_v4()),
        SessionId::from(Uuid::new_v4()),
    );
    PgRepository::new(pool.clone())
        .publish(show(&[(a, 100), (b, 50)]))
        .await
        .unwrap();

    let Json(envelope): Json<Envelope<DomainEvent>> = sqlx::query_scalar(
        "select payload from outbox where subject = 'taquilla.catalog.show_published'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let handler = BookingHandler::new(Arc::new(ManualClock::new(now())));
    let mut tx = pool.begin().await.unwrap();
    handler.handle(&mut tx, &envelope).await.unwrap();
    tx.commit().await.unwrap();

    assert_eq!(
        stock_row(&pool, a).await,
        Some(("concert".into(), 100, 0, 3_000))
    );
    assert_eq!(
        stock_row(&pool, b).await,
        Some(("concert".into(), 50, 0, 3_000))
    );
}

/// The catalog alone is not enough: until booking has the session in
/// stock, it cannot sell it.
#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn a_session_not_in_stock_cannot_be_sold(pool: PgPool) {
    let session = SessionId::from(Uuid::new_v4());
    PgRepository::new(pool.clone())
        .publish(show(&[(session, 10)]))
        .await
        .unwrap();
    let store = BookingStore::new(pool.clone(), BookingConfig::default());

    let error = store
        .reserve(&request(session, 1), now())
        .await
        .unwrap_err();
    assert!(matches!(error, BookingError::SessionNotFound(id) if id == session));
}

/// The same event twice must not reset the places already sold.
#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn stocking_twice_keeps_the_sales(pool: PgPool) {
    let session = session(&pool, ShowKind::Cinema, 10, 900).await;
    let store = BookingStore::new(pool.clone(), BookingConfig::default());
    store.reserve(&request(session, 4), now()).await.unwrap();

    let again = [PublishedSession {
        session_id: session,
        kind: ShowKind::Cinema,
        capacity: 10,
        price_cents: 900,
    }];
    let mut conn = pool.acquire().await.unwrap();
    assert_eq!(inventory::stock(&mut conn, &again).await.unwrap(), 0);
    assert_eq!(stock_row(&pool, session).await.unwrap().2, 4);
}

/// The safety net of the schema: even a buggy `update` cannot sell more
/// places than the session has.
#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn the_database_refuses_to_oversell(pool: PgPool) {
    let session = session(&pool, ShowKind::Sports, 10, 2_000).await;

    let error = sqlx::query("update inventory set sold = capacity + 1 where session_id = $1")
        .bind(session.as_uuid())
        .execute(&pool)
        .await
        .unwrap_err();
    let error = error.as_database_error().expect("a database error");
    assert_eq!(error.constraint(), Some("inventory_sold_within_capacity"));

    let sold_out = sqlx::query("update inventory set sold = capacity where session_id = $1")
        .bind(session.as_uuid())
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(sold_out.rows_affected(), 1);
}
