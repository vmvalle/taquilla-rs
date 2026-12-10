//! Helpers shared by the integration tests of this crate. A `tests/common/`
//! directory is not compiled as a test binary of its own; each test file
//! includes it with `mod common;`.

#![allow(dead_code, reason = "each test binary uses a different subset")]

use chrono::{DateTime, TimeDelta, TimeZone, Utc};
use sqlx::PgPool;
use taquilla_catalog::PgRepository;
use taquilla_catalog::repository::CatalogRepository;
use taquilla_domain::show::{Capacity, Session, Show, ShowKind};
use taquilla_domain::{Money, SessionId, ShowId};
use uuid::Uuid;

/// The business clock of the tests.
pub fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2027, 1, 1, 12, 0, 0).unwrap()
}

/// Publishes a show with one general-admission session, stocks it in
/// booking's inventory and returns it.
pub async fn session(pool: &PgPool, kind: ShowKind, capacity: u32, price: i64) -> SessionId {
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
    // The catalog stores the show and announces it; booking stocks the
    // sessions, as its consumer does when `ShowPublished` arrives.
    taquilla_booking::inventory::stock_show(pool, &show)
        .await
        .unwrap();
    PgRepository::new(pool.clone()).publish(show).await.unwrap();
    session
}
