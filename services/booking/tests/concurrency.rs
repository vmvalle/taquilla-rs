//! Bookings against a real PostgreSQL, with many buyers at once.
//!
//! ```text
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//!     cargo test -p taquilla-booking --test concurrency -- --ignored
//! ```

use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use taquilla_booking::expiration::{Released, release_expired};
use taquilla_booking::{BookingConfig, BookingRequest, BookingStore, Strategy};
use taquilla_catalog::PgRepository;
use taquilla_catalog::repository::CatalogRepository;
use taquilla_domain::show::{Capacity, Session, Show, ShowKind};
use taquilla_domain::{BookingError, Money, SessionId, ShowId};
use tokio::task::JoinSet;
use uuid::Uuid;

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 1, 12, 0, 0).unwrap()
}

/// Publishes a show with one general-admission session and returns it.
async fn session(pool: &PgPool, kind: ShowKind, capacity: u32, price: i64) -> SessionId {
    let session = SessionId::from(Uuid::new_v4());
    let show = Show {
        id: ShowId::from(Uuid::new_v4()),
        title: "Prueba de carga".into(),
        kind,
        city: "Madrid".into(),
        venue: "Sala de pruebas".into(),
        description: None,
        sessions: vec![Session {
            id: session,
            starts_at: now() + TimeDelta::days(30),
            price: Money::from_cents(price),
            capacity: Capacity::General { capacity },
        }],
    };
    PgRepository::new(pool.clone()).publish(show).await.unwrap();
    session
}

async fn sold(pool: &PgPool, session: SessionId) -> i32 {
    sqlx::query_scalar("select sold from sessions where id = $1")
        .bind(session.as_uuid())
        .fetch_one(pool)
        .await
        .unwrap()
}

/// A pool larger than the default one of `#[sqlx::test]`, so that many
/// transactions really run at the same time. A pool of 1 would make any
/// strategy pass by serializing everything.
async fn wide(pool: &PgPool) -> PgPool {
    PgPoolOptions::new()
        .max_connections(20)
        .connect_with((*pool.connect_options()).clone())
        .await
        .unwrap()
}

fn store(pool: PgPool, strategy: Strategy) -> BookingStore {
    BookingStore::new(
        pool,
        BookingConfig {
            strategy,
            ..BookingConfig::default()
        },
    )
}

/// 1 000 concurrent buyers for 100 places. Returns the places sold
/// according to the successful bookings.
async fn stampede(pool: PgPool, strategy: Strategy, quantity: impl Fn(u32) -> u32) -> u32 {
    let session = session(&pool, ShowKind::Sports, 100, 2_000).await;
    let store = store(wide(&pool).await, strategy);

    let mut buyers = JoinSet::new();
    for buyer in 0..1_000 {
        let store = store.clone();
        let request = BookingRequest {
            session,
            quantity: quantity(buyer),
            idempotency_key: format!("{session}-buyer-{buyer}"),
        };
        buyers.spawn(async move { store.reserve(&request, now()).await });
    }

    let mut booked = 0;
    while let Some(result) = buyers.join_next().await {
        match result.expect("a buyer task panicked") {
            Ok(reservation) => booked += reservation.quantity,
            Err(BookingError::InsufficientCapacity { .. }) => {}
            Err(other) => panic!("{strategy}: unexpected error {other}"),
        }
    }
    let sold = u32::try_from(sold(&pool, session).await).unwrap();
    assert_eq!(booked, sold, "{strategy}: bookings and counter disagree");
    assert!(sold <= 100, "{strategy}: oversold {sold} of 100");
    sold
}

#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn atomic_sells_exactly_the_capacity(pool: PgPool) {
    assert_eq!(stampede(pool, Strategy::Atomic, |_| 1).await, 100);
}

#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn pessimistic_sells_exactly_the_capacity(pool: PgPool) {
    assert_eq!(stampede(pool, Strategy::Pessimistic, |_| 1).await, 100);
}

#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn optimistic_sells_exactly_the_capacity(pool: PgPool) {
    let strategy = Strategy::Optimistic { max_retries: 1_000 };
    assert_eq!(stampede(pool, strategy, |_| 1).await, 100);
}

/// With 1 to 4 places per buyer the session may end with 1-3 places that
/// nobody's request fits, but never with one place too many.
#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn no_strategy_oversells_with_mixed_quantities(pool: PgPool) {
    for strategy in [
        Strategy::Atomic,
        Strategy::Pessimistic,
        Strategy::Optimistic { max_retries: 1_000 },
    ] {
        let sold = stampede(pool.clone(), strategy, |buyer| buyer % 4 + 1).await;
        assert!(sold >= 97, "{strategy}: only {sold} sold");
    }
}

#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn the_same_key_books_once(pool: PgPool) {
    let session = session(&pool, ShowKind::Cinema, 10, 900).await;
    let store = store(pool.clone(), Strategy::Atomic);
    let request = BookingRequest {
        session,
        quantity: 2,
        idempotency_key: "purchase-42".into(),
    };

    let first = store.reserve(&request, now()).await.unwrap();
    let again = store.reserve(&request, now()).await.unwrap();
    assert!(!first.replayed);
    assert!(again.replayed);
    assert_eq!(again.id, first.id);
    assert_eq!(sold(&pool, session).await, 2);
}

/// Twenty retries of the same purchase **at the same time**: the unique
/// index on the key makes all but one roll back.
#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn concurrent_retries_book_once(pool: PgPool) {
    let session = session(&pool, ShowKind::Cinema, 10, 900).await;
    let store = store(wide(&pool).await, Strategy::Atomic);
    let request = BookingRequest {
        session,
        quantity: 3,
        idempotency_key: "double-click".into(),
    };

    let mut retries = JoinSet::new();
    for _ in 0..20 {
        let (store, request) = (store.clone(), request.clone());
        retries.spawn(async move { store.reserve(&request, now()).await.unwrap().id });
    }
    let ids: Vec<_> = retries.join_all().await;
    assert!(ids.iter().all(|id| *id == ids[0]));
    assert_eq!(sold(&pool, session).await, 3);
}

#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn explains_why_a_booking_failed(pool: PgPool) {
    let session = session(&pool, ShowKind::Cinema, 2, 900).await;
    for strategy in Strategy::ALL {
        let store = store(pool.clone(), strategy);
        let missing = SessionId::from(Uuid::new_v4());
        let request = |session, quantity, key: &str| BookingRequest {
            session,
            quantity,
            idempotency_key: format!("{strategy}-{key}"),
        };

        let error = store
            .reserve(&request(missing, 1, "a"), now())
            .await
            .unwrap_err();
        assert_eq!(error, BookingError::SessionNotFound(missing));

        let error = store
            .reserve(&request(session, 3, "b"), now())
            .await
            .unwrap_err();
        assert_eq!(
            error,
            BookingError::InsufficientCapacity {
                requested: 3,
                available: 2
            }
        );
    }
}

/// The dynamic price of a concert uses the occupancy before the booking:
/// +50 % at full capacity, so +25 % when half full.
#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn concerts_get_dearer_as_they_fill_up(pool: PgPool) {
    let session = session(&pool, ShowKind::Concert, 10, 1_000).await;
    let store = store(pool, Strategy::Atomic);
    let book = |quantity, key: &str| BookingRequest {
        session,
        quantity,
        idempotency_key: key.into(),
    };

    let empty = store.reserve(&book(5, "first"), now()).await.unwrap();
    let half = store.reserve(&book(1, "second"), now()).await.unwrap();
    assert_eq!(empty.total, Money::from_cents(5_000));
    assert_eq!(half.total, Money::from_cents(1_250));
}

#[sqlx::test(migrator = "taquilla_booking::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn expired_bookings_give_their_places_back(pool: PgPool) {
    let session = session(&pool, ShowKind::Sports, 10, 2_000).await;
    let store = store(pool.clone(), Strategy::Atomic);
    let book = |quantity, key: &str| BookingRequest {
        session,
        quantity,
        idempotency_key: key.into(),
    };
    for key in ["a", "b"] {
        store.reserve(&book(5, key), now()).await.unwrap();
    }
    assert!(store.reserve(&book(1, "late"), now()).await.is_err());

    // The hold is 10 minutes: nothing has expired after 5.
    let early = release_expired(&pool, now() + TimeDelta::minutes(5), 100).await;
    assert_eq!(early.unwrap(), Released::default());

    let released = release_expired(&pool, now() + TimeDelta::minutes(11), 100).await;
    assert_eq!(
        released.unwrap(),
        Released {
            bookings: 2,
            places: 10
        }
    );
    assert_eq!(sold(&pool, session).await, 0);
    let status: Vec<String> = sqlx::query_scalar("select status from bookings")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(status, ["expired", "expired"]);

    // The places can be sold again.
    let later = now() + TimeDelta::minutes(12);
    assert!(store.reserve(&book(8, "again"), later).await.is_ok());
}
