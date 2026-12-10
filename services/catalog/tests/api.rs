//! The API tested without a network: the `Router` is a `tower::Service`, and
//! `oneshot` sends it a single request in memory, like Spring's `MockMvc`.

use std::sync::Arc;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use chrono::{TimeZone, Utc};
use serde_json::{Value, json};
use taquilla_catalog::api::CORRELATION_ID;
use taquilla_catalog::{AppState, MemoryRepository, app};
use taquilla_domain::catalog::Catalog;
use taquilla_domain::clock::ManualClock;
use tower::ServiceExt;

const SEED: &str = include_str!("../../../data/seed.json");

/// The app over the seed catalog, with the business clock at 1 Jan 2027.
fn seeded() -> Router {
    with_catalog(Catalog::from_json(SEED).unwrap())
}

fn with_catalog(catalog: Catalog) -> Router {
    let clock = ManualClock::new(Utc.with_ymd_and_hms(2027, 1, 1, 0, 0, 0).unwrap());
    app(AppState::new(
        MemoryRepository::new(catalog),
        Arc::new(clock),
    ))
}

/// Sends one request and returns the status, the headers and the JSON body.
async fn send(app: Router, request: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Value) {
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    let body = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, headers, body)
}

fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

fn post_json(uri: &str, body: &Value) -> Request<Body> {
    Request::post(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

fn titles(body: &Value) -> Vec<&str> {
    body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|show| show["title"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn health_answers_ok() {
    let (status, _, body) = send(seeded(), get("/health")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "ok");
}

#[tokio::test]
async fn empty_catalog_lists_nothing() {
    let (status, _, body) = send(with_catalog(Catalog::new()), get("/shows")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({ "items": [], "page": 0, "size": 20, "total": 0 })
    );
}

#[tokio::test]
async fn filter_by_city_and_kind() {
    let (status, _, body) = send(seeded(), get("/shows?city=madrid&kind=concert")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(titles(&body), ["Noche de jazz", "Rock en el Palacio"]);
    assert_eq!(body["total"], 2);
}

#[tokio::test]
async fn q_uses_the_search_syntax_and_params_override_it() {
    let (_, _, body) = send(seeded(), get("/shows?q=noche%20city:sevilla")).await;
    assert_eq!(titles(&body), ["Noche de terror"]);

    let (_, _, body) = send(seeded(), get("/shows?q=noche%20city:sevilla&city=Madrid")).await;
    assert_eq!(titles(&body), ["Noche de jazz"]);
}

#[tokio::test]
async fn pages_are_clamped() {
    let (_, _, body) = send(seeded(), get("/shows?page=2&size=5")).await;
    assert_eq!(
        (
            body["items"].as_array().unwrap().len(),
            body["total"].as_u64()
        ),
        (2, Some(12))
    );

    let (_, _, body) = send(seeded(), get("/shows?size=1000")).await;
    assert_eq!(body["size"], 100);
}

#[tokio::test]
async fn bad_query_strings_are_400() {
    let (status, _, body) = send(seeded(), get("/shows?kind=opera")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("opera"));

    let (status, _, _) = send(seeded(), get("/shows?q=kind:opera")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn existing_show_detail() {
    let uri = "/shows/5b0f6a1e-0000-4000-8000-000000000005";
    let (status, _, body) = send(seeded(), get(uri)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["title"], "Final de copa");
    assert_eq!(body["session_count"], 1);
    assert_eq!(body["first_session"], "2027-04-24T19:00:00Z");
}

#[tokio::test]
async fn missing_show_is_404_and_bad_id_is_400() {
    let (status, _, body) =
        send(seeded(), get("/shows/5b0f6a1e-0000-4000-8000-000000000099")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body, json!({ "error": "not found" }));

    let (status, _, _) = send(seeded(), get("/shows/not-a-uuid")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn sessions_with_availability() {
    let uri = "/shows/5b0f6a1e-0000-4000-8000-000000000009/sessions";
    let (status, _, body) = send(seeded(), get(uri)).await;
    assert_eq!(status, StatusCode::OK);
    let sessions = body.as_array().unwrap();
    assert_eq!(sessions.len(), 2);
    assert_eq!(sessions[0]["available"], 60);
    assert_eq!(sessions[0]["capacity"]["type"], "seats");
}

fn new_show(starts_at: &str) -> Value {
    json!({
        "title": "Jazz en el parque",
        "kind": "concert",
        "city": "Madrid",
        "venue": "Parque del Retiro",
        "sessions": [{
            "starts_at": starts_at,
            "price": 2500,
            "capacity": { "type": "general", "layout": { "capacity": 800 } }
        }]
    })
}

#[tokio::test]
async fn create_then_find() {
    let app = seeded();
    let (status, headers, body) = send(
        app.clone(),
        post_json("/shows", &new_show("2027-07-01T20:00:00Z")),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let location = headers[header::LOCATION].to_str().unwrap().to_owned();
    assert_eq!(location, format!("/shows/{}", body["id"].as_str().unwrap()));

    // The router shares its state: the new show is visible to the next request.
    let (status, _, found) = send(app, get(&location)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(found["title"], "Jazz en el parque");
}

#[tokio::test]
async fn invalid_shows_are_422() {
    let (status, _, body) = send(
        seeded(),
        post_json("/shows", &new_show("2026-12-31T20:00:00Z")),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body["error"].as_str().unwrap().contains("in the past"));

    let mut blank = new_show("2027-07-01T20:00:00Z");
    blank["title"] = json!("   ");
    let (status, _, body) = send(seeded(), post_json("/shows", &blank)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"], "the title is empty");

    let mut no_sessions = new_show("2027-07-01T20:00:00Z");
    no_sessions["sessions"] = json!([]);
    let (status, _, _) = send(seeded(), post_json("/shows", &no_sessions)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn malformed_json_is_400_with_a_json_error() {
    let request = Request::post("/shows")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from("{ not json"))
        .unwrap();
    let (status, _, body) = send(seeded(), request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn json_of_the_wrong_shape_is_422() {
    let (status, _, body) = send(seeded(), post_json("/shows", &json!({ "title": "x" }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(
        body["error"]
            .as_str()
            .unwrap()
            .contains("missing field `kind`")
    );
}

#[tokio::test]
async fn correlation_id_is_generated_or_propagated() {
    let (_, headers, _) = send(seeded(), get("/health")).await;
    let generated = headers[&CORRELATION_ID].to_str().unwrap();
    assert!(uuid::Uuid::parse_str(generated).is_ok());

    let request = Request::get("/health")
        .header(&CORRELATION_ID, "abc-123")
        .body(Body::empty())
        .unwrap();
    let (_, headers, _) = send(seeded(), request).await;
    assert_eq!(headers[&CORRELATION_ID], "abc-123");
}
