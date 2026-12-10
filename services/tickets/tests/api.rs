//! The tickets API against PostgreSQL: listing, QR and door validation.
//!
//! ```text
//! docker compose up -d postgres
//! DATABASE_URL=postgres://taquilla:taquilla@localhost:5432/taquilla \
//!     cargo test -p taquilla-tickets --test api -- --ignored
//! ```

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use taquilla_domain::{BookingId, SessionId};
use taquilla_tickets::api::{AppState, app};
use taquilla_tickets::saga::issue;
use taquilla_tickets::signing::SigningKeys;
use tower::ServiceExt;
use uuid::Uuid;

const KEYS: &str = "k1:000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, Vec<u8>) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    (
        status,
        to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap()
            .to_vec(),
    )
}

fn validate(code: &str) -> Request<Body> {
    Request::post("/tickets/validate")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "code": code }).to_string()))
        .unwrap()
}

#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn a_ticket_gets_in_once(pool: PgPool) {
    let booking = BookingId::from(Uuid::new_v4());
    let session = SessionId::from(Uuid::new_v4());
    let mut tx = pool.begin().await.unwrap();
    let issued = issue(&mut tx, booking, session, 2).await.unwrap();
    assert_eq!(issued.len(), 2);
    assert!(
        issue(&mut tx, booking, session, 2)
            .await
            .unwrap()
            .is_empty(),
        "issuing twice inserts nothing"
    );
    tx.commit().await.unwrap();

    let app = app(AppState::new(pool, SigningKeys::parse(KEYS).unwrap()));
    let (status, body) = send(
        &app,
        Request::get(format!("/bookings/{booking}/tickets"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let tickets: Value = serde_json::from_slice(&body).unwrap();
    let code = tickets[0]["code"].as_str().unwrap().to_owned();
    let ticket = tickets[0]["id"].as_str().unwrap().to_owned();

    let (status, body) = send(&app, validate(&code)).await;
    assert_eq!(status, StatusCode::OK);
    let admitted: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(admitted["booking_id"], booking.to_string());

    // The same QR a second time: already used.
    assert_eq!(send(&app, validate(&code)).await.0, StatusCode::CONFLICT);

    // A forged code never reaches the database.
    let forged = format!("{}.k1.{}", Uuid::new_v4(), "00".repeat(32));
    assert_eq!(send(&app, validate(&forged)).await.0, StatusCode::FORBIDDEN);

    // A genuine signature for a ticket this database does not have.
    let keys = SigningKeys::parse(KEYS).unwrap();
    let stranger = keys.sign(Uuid::new_v4());
    assert_eq!(
        send(&app, validate(&stranger)).await.0,
        StatusCode::NOT_FOUND
    );

    let response = app
        .clone()
        .oneshot(
            Request::get(format!("/tickets/{ticket}/qr.svg"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "image/svg+xml");
}

/// Two doors scan the same ticket at the same moment: one lets it in.
#[sqlx::test(migrations = "../../migrations")]
#[ignore = "needs PostgreSQL"]
async fn two_doors_at_once_let_one_in(pool: PgPool) {
    let booking = BookingId::from(Uuid::new_v4());
    let mut tx = pool.begin().await.unwrap();
    let ticket = issue(&mut tx, booking, SessionId::from(Uuid::new_v4()), 1)
        .await
        .unwrap()[0];
    tx.commit().await.unwrap();
    let keys = SigningKeys::parse(KEYS).unwrap();
    let code = keys.sign(ticket);
    let app = app(AppState::new(pool, keys));

    let doors: Vec<_> = (0..8)
        .map(|_| {
            let (app, code) = (app.clone(), code.clone());
            tokio::spawn(async move { send(&app, validate(&code)).await.0 })
        })
        .collect();
    let mut admitted = 0;
    for door in doors {
        if door.await.unwrap() == StatusCode::OK {
            admitted += 1;
        }
    }
    assert_eq!(admitted, 1);
}
