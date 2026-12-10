//! The gateway against a **fake** booking service: a real gRPC server on an
//! ephemeral port that answers from memory. No database needed, and every
//! translation HTTP → gRPC → HTTP is exercised for real.

use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use taquilla_gateway::{AppState, app};
use taquilla_proto::booking::v1::booking_client::BookingClient;
use taquilla_proto::booking::v1::booking_server::{Booking, BookingServer};
use taquilla_proto::booking::v1::{
    Availability, BookingReply, BookingState, CancelBookingRequest, ConfirmPaymentRequest,
    GetBookingRequest, ReserveTicketsRequest, WatchAvailabilityRequest,
};
use tokio::net::TcpListener;
use tokio_stream::Stream;
use tokio_stream::wrappers::TcpListenerStream;
use tonic::{Response, Status};
use tower::ServiceExt;

const SESSION: &str = "9c3d2b7a-0000-4000-8000-000000000001";
const BOOKING: &str = "11111111-0000-4000-8000-000000000001";

/// Answers like the booking service would, and remembers the correlation
/// id it received.
#[derive(Clone, Default)]
struct FakeBooking {
    correlation_ids: Arc<Mutex<Vec<String>>>,
}

fn booking(state: BookingState, replayed: bool) -> BookingReply {
    BookingReply {
        id: BOOKING.into(),
        session_id: SESSION.into(),
        quantity: 2,
        state: state.into(),
        total_cents: 1_800,
        expires_at_unix: 1_800_000_000,
        replayed,
    }
}

#[tonic::async_trait]
impl Booking for FakeBooking {
    async fn reserve_tickets(
        &self,
        request: tonic::Request<ReserveTicketsRequest>,
    ) -> Result<Response<BookingReply>, Status> {
        if let Some(id) = request.metadata().get("x-correlation-id") {
            let id = id.to_str().unwrap_or_default().to_owned();
            self.correlation_ids.lock().unwrap().push(id);
        }
        let request = request.into_inner();
        match request.quantity {
            8 => Err(Status::resource_exhausted(
                "not enough capacity: requested 8, available 2",
            )),
            9 => Err(Status::invalid_argument(
                "the quantity must be between 1 and 8",
            )),
            _ if request.idempotency_key == "seen" => {
                Ok(Response::new(booking(BookingState::Pending, true)))
            }
            _ => Ok(Response::new(booking(BookingState::Pending, false))),
        }
    }

    async fn get_booking(
        &self,
        request: tonic::Request<GetBookingRequest>,
    ) -> Result<Response<BookingReply>, Status> {
        if request.into_inner().booking_id == BOOKING {
            Ok(Response::new(booking(BookingState::Paid, false)))
        } else {
            Err(Status::not_found("booking does not exist"))
        }
    }

    async fn cancel_booking(
        &self,
        _: tonic::Request<CancelBookingRequest>,
    ) -> Result<Response<BookingReply>, Status> {
        Err(Status::unavailable(
            "the booking store failed: database unavailable",
        ))
    }

    async fn confirm_payment(
        &self,
        _: tonic::Request<ConfirmPaymentRequest>,
    ) -> Result<Response<BookingReply>, Status> {
        Err(Status::unimplemented("not used by the gateway"))
    }

    type WatchAvailabilityStream = Pin<Box<dyn Stream<Item = Result<Availability, Status>> + Send>>;

    async fn watch_availability(
        &self,
        request: tonic::Request<WatchAvailabilityRequest>,
    ) -> Result<Response<Self::WatchAvailabilityStream>, Status> {
        let session_id = request.into_inner().session_id;
        let changes = [10, 6].map(|available| {
            Ok(Availability {
                session_id: session_id.clone(),
                available,
                capacity: 10,
            })
        });
        Ok(Response::new(Box::pin(tokio_stream::iter(changes))))
    }
}

async fn gateway() -> (Router, FakeBooking) {
    let fake = FakeBooking::default();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(
        tonic::transport::Server::builder()
            .add_service(BookingServer::new(fake.clone()))
            .serve_with_incoming(TcpListenerStream::new(listener)),
    );
    let client = BookingClient::connect(format!("http://{addr}"))
        .await
        .unwrap();
    let state = AppState {
        booking: client,
        deadline: Duration::from_secs(2),
    };
    (app(state), fake)
}

async fn send(app: Router, request: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Value) {
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    let body = serde_json::from_slice(&bytes)
        .unwrap_or_else(|_| Value::String(String::from_utf8_lossy(&bytes).into_owned()));
    (status, headers, body)
}

fn post_booking(quantity: u32, key: Option<&str>) -> Request<Body> {
    let mut request = Request::post("/bookings").header(header::CONTENT_TYPE, "application/json");
    if let Some(key) = key {
        request = request.header("idempotency-key", key);
    }
    request
        .header("x-correlation-id", "test-correlation")
        .body(Body::from(
            json!({ "session_id": SESSION, "quantity": quantity }).to_string(),
        ))
        .unwrap()
}

#[tokio::test]
async fn a_new_booking_is_created() {
    let (app, fake) = gateway().await;
    let (status, headers, body) = send(app, post_booking(2, Some("k1"))).await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(headers[header::LOCATION], format!("/bookings/{BOOKING}"));
    assert_eq!(body["state"], "pending");
    assert_eq!(body["expires_at"], "2027-01-15T08:00:00Z");
    // The correlation id travelled as gRPC metadata.
    assert_eq!(*fake.correlation_ids.lock().unwrap(), ["test-correlation"]);
}

#[tokio::test]
async fn a_repeated_key_answers_200_with_the_original() {
    let (app, _) = gateway().await;
    let (status, _, body) = send(app, post_booking(2, Some("seen"))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["id"], BOOKING);
}

#[tokio::test]
async fn sold_out_is_a_409() {
    let (app, _) = gateway().await;
    let (status, _, body) = send(app, post_booking(8, Some("k1"))).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        body["error"],
        "not enough capacity: requested 8, available 2"
    );
}

#[tokio::test]
async fn an_invalid_argument_is_a_422() {
    let (app, _) = gateway().await;
    let (status, _, _) = send(app, post_booking(9, Some("k1"))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn the_idempotency_key_is_required() {
    let (app, fake) = gateway().await;
    let (status, _, body) = send(app, post_booking(2, None)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert!(body["error"].as_str().unwrap().contains("Idempotency-Key"));
    assert!(
        fake.correlation_ids.lock().unwrap().is_empty(),
        "booking was called"
    );
}

#[tokio::test]
async fn get_and_missing_booking() {
    let (app, _) = gateway().await;
    let get = |id: &str| {
        Request::get(format!("/bookings/{id}"))
            .body(Body::empty())
            .unwrap()
    };

    let (status, _, body) = send(app.clone(), get(BOOKING)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["state"], "paid");

    let (status, _, _) = send(app, get("22222222-0000-4000-8000-000000000002")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_unavailable_service_is_a_503_without_details() {
    let (app, _) = gateway().await;
    let request = Request::delete(format!("/bookings/{BOOKING}"))
        .body(Body::empty())
        .unwrap();
    let (status, _, body) = send(app, request).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"], "service unavailable");
}

#[tokio::test]
async fn availability_is_streamed_as_server_sent_events() {
    let (app, _) = gateway().await;
    let request = Request::get(format!("/sessions/{SESSION}/availability"))
        .body(Body::empty())
        .unwrap();
    let response = app.oneshot(request).await.unwrap();
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/event-stream"
    );

    // The fake stream ends after two messages, so the body ends too.
    let body = to_bytes(response.into_body(), 1 << 20).await.unwrap();
    let text = String::from_utf8(body.to_vec()).unwrap();
    let events: Vec<&str> = text
        .lines()
        .filter(|line| line.starts_with("data:"))
        .collect();
    assert_eq!(events.len(), 2, "{text}");
    assert!(events[1].contains("\"available\":6"), "{text}");
    assert!(text.contains("event: availability"));
}
