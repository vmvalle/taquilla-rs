//! The PostgreSQL repository against a real database.
//!
//! `#[sqlx::test]` creates a fresh database for each test, applies the
//! migrations and drops it afterwards: tests never see each other's data,
//! like Testcontainers but without starting a container per test.
//!
//! They need a PostgreSQL server, so they are `#[ignore]`d by default:
//!
//! ```text
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//!     cargo test -p taquilla-catalog --test postgres -- --ignored
//! ```

use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use chrono::{TimeZone, Utc};
use serde_json::Value;
use sqlx::PgPool;
use taquilla_catalog::repository::{CatalogRepository, RepoError};
use taquilla_catalog::{AppState, MemoryRepository, PgRepository, app};
use taquilla_domain::catalog::{Catalog, Filter};
use taquilla_domain::clock::ManualClock;
use taquilla_domain::show::{Capacity, Seat, Session, Show, ShowKind, Zone};
use taquilla_domain::{Money, PublishError, SessionId, ShowId};
use tower::ServiceExt;
use uuid::Uuid;

const SEED: &str = include_str!("../../../data/seed.json");

fn seed() -> Catalog {
    Catalog::from_json(SEED).unwrap()
}

async fn seeded(pool: PgPool) -> PgRepository {
    let repo = PgRepository::new(pool);
    for show in seed().shows() {
        repo.publish(show.clone()).await.unwrap();
    }
    repo
}

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

/// A show with a zoned session and a seated one, the earliest second.
fn festival() -> Show {
    let at = |day| Utc.with_ymd_and_hms(2027, 6, day, 21, 0, 0).unwrap();
    Show {
        id: ShowId::from(id(1)),
        title: "Festival de Verano".into(),
        kind: ShowKind::Concert,
        city: "Valencia".into(),
        venue: "Ciudad de las Artes".into(),
        description: Some("Tres escenarios".into()),
        sessions: vec![
            Session {
                id: SessionId::from(id(10)),
                starts_at: at(12),
                price: Money::from_cents(3_000),
                capacity: Capacity::Zones(vec![
                    Zone {
                        name: "floor".into(),
                        capacity: 800,
                        price: Money::from_cents(4_500),
                    },
                    Zone {
                        name: "stand".into(),
                        capacity: 1_200,
                        price: Money::from_cents(3_000),
                    },
                ]),
            },
            Session {
                id: SessionId::from(id(11)),
                starts_at: at(11),
                price: Money::from_cents(4_000),
                capacity: Capacity::Seats(vec![
                    Seat { row: 1, number: 1 },
                    Seat { row: 1, number: 2 },
                ]),
            },
        ],
    }
}

#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn publishes_a_show_with_its_sessions(pool: PgPool) {
    let repo = PgRepository::new(pool);
    let show = festival();
    repo.publish(show.clone()).await.unwrap();

    let stored = repo
        .find(show.id)
        .await
        .unwrap()
        .expect("the show was stored");
    // Sessions come back ordered by start time.
    let mut expected = show;
    expected.sessions.reverse();
    assert_eq!(stored, expected);
}

#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn missing_show_is_none(pool: PgPool) {
    let repo = seeded(pool).await;
    assert_eq!(repo.find(ShowId::from(id(404))).await.unwrap(), None);
}

#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn searches_by_city_ignoring_case(pool: PgPool) {
    let repo = seeded(pool).await;
    let filter = Filter {
        city: Some(" MADRID ".into()),
        ..Filter::default()
    };
    let found = repo.search(&filter, 0, 100).await.unwrap();
    assert_eq!(found.total, 5);
    assert!(found.shows.iter().all(|show| show.city == "Madrid"));
    assert!(found.shows.iter().all(|show| !show.sessions.is_empty()));
}

/// Both repositories must find exactly the same shows, in the same order,
/// on every page: the database is a drop-in replacement for memory.
#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn finds_the_same_as_the_memory_repository(pool: PgPool) {
    let postgres = seeded(pool).await;
    let memory = MemoryRepository::new(seed());
    let filters = [
        Filter::default(),
        Filter {
            kind: Some(ShowKind::Cinema),
            ..Filter::default()
        },
        Filter {
            city: Some("barcelona".into()),
            text: Some("NOCHE".into()),
            ..Filter::default()
        },
        Filter {
            text: Some("zzz".into()),
            ..Filter::default()
        },
    ];
    for filter in &filters {
        for (page, size) in [(0, 5), (1, 5), (2, 5), (9, 5)] {
            assert_eq!(
                postgres.search(filter, page, size).await.unwrap(),
                memory.search(filter, page, size).await.unwrap(),
                "{filter:?}, page {page} of {size}"
            );
        }
    }
}

#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn duplicate_id_is_rejected(pool: PgPool) {
    let repo = PgRepository::new(pool);
    repo.publish(festival()).await.unwrap();
    let error = repo.publish(festival()).await.unwrap_err();
    assert!(matches!(
        error,
        RepoError::Publish(PublishError::AlreadyExists(id)) if id == festival().id
    ));
}

#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn blank_title_never_reaches_the_database(pool: PgPool) {
    let repo = PgRepository::new(pool);
    let mut show = festival();
    show.title = "  ".into();
    let error = repo.publish(show).await.unwrap_err();
    assert!(matches!(
        error,
        RepoError::Publish(PublishError::EmptyTitle)
    ));
}

/// A failing session insert rolls back the show inserted just before it,
/// in the same transaction.
#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn a_failed_publish_leaves_nothing_behind(pool: PgPool) {
    let repo = PgRepository::new(pool);
    let mut show = festival();
    show.sessions[1].id = show.sessions[0].id;
    let error = repo.publish(show).await.unwrap_err();
    assert!(matches!(error, RepoError::Database(_)), "{error:?}");
    assert_eq!(repo.find(festival().id).await.unwrap(), None);
    assert_eq!(outbox_subjects(repo.pool()).await, Vec::<String>::new());
}

async fn outbox_subjects(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("select subject from outbox order by seq")
        .fetch_all(pool)
        .await
        .unwrap()
}

/// Publishing writes `ShowPublished` to the outbox (chapter 14), once.
#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn publishing_announces_the_show(pool: PgPool) {
    let repo = PgRepository::new(pool);
    repo.publish(festival()).await.unwrap();
    repo.publish(festival()).await.unwrap_err();
    assert_eq!(
        outbox_subjects(repo.pool()).await,
        ["taquilla.catalog.show_published"]
    );
}

/// The safety net of the schema: even a buggy `update` cannot sell more
/// places than the session has.
#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn the_database_refuses_to_oversell(pool: PgPool) {
    let repo = PgRepository::new(pool.clone());
    repo.publish(festival()).await.unwrap();

    let error = sqlx::query("update sessions set sold = capacity + 1 where id = $1")
        .bind(id(10))
        .execute(&pool)
        .await
        .unwrap_err();
    let error = error.as_database_error().expect("a database error");
    assert_eq!(error.constraint(), Some("sold_within_capacity"));

    let sold_out = sqlx::query("update sessions set sold = capacity where id = $1")
        .bind(id(10))
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(sold_out.rows_affected(), 1);
}

/// Rows are checked on the way in: a capacity that does not match its
/// layout is reported, not silently served.
#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn a_corrupt_row_is_reported(pool: PgPool) {
    let repo = PgRepository::new(pool.clone());
    repo.publish(festival()).await.unwrap();
    sqlx::query("update sessions set capacity = 1 where id = $1")
        .bind(id(10))
        .execute(&pool)
        .await
        .unwrap();

    let error = repo.find(festival().id).await.unwrap_err();
    assert!(matches!(error, RepoError::CorruptRow(_)), "{error:?}");
}

/// The HTTP API of chapter 10 on top of PostgreSQL.
#[sqlx::test(migrator = "taquilla_catalog::repository::MIGRATOR")]
#[ignore = "needs PostgreSQL"]
async fn the_api_runs_on_postgres(pool: PgPool) {
    let clock = ManualClock::new(Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap());
    let app = app(AppState::new(seeded(pool).await, Arc::new(clock)));

    let request = Request::get("/shows?city=sevilla&size=2")
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["total"], 3);
    assert_eq!(body["items"].as_array().unwrap().len(), 2);
}
