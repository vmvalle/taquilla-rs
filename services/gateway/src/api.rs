//! Routes of the public API and their translation to gRPC.

use std::convert::Infallible;
use std::time::Duration;

use axum::extract::rejection::{JsonRejection, PathRejection};
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, Request, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use taquilla_proto::booking::v1::booking_client::BookingClient;
use taquilla_proto::booking::v1::{
    Availability, BookingReply, BookingState, CancelBookingRequest, GetBookingRequest,
    ReserveTicketsRequest, WatchAvailabilityRequest,
};
use tokio_stream::{Stream, StreamExt};
use tonic::metadata::MetadataValue;
use tonic::transport::Channel;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::{DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::error::ApiError;

/// Header that identifies a request across services and logs.
pub const CORRELATION_ID: HeaderName = HeaderName::from_static("x-correlation-id");
/// Header with the client's idempotency key for `POST /bookings`.
pub const IDEMPOTENCY_KEY: HeaderName = HeaderName::from_static("idempotency-key");

/// What the handlers share. `BookingClient<Channel>` is cheap to clone:
/// every clone multiplexes its calls over the same HTTP/2 connection.
#[derive(Debug, Clone)]
pub struct AppState {
    /// Client of the internal booking service.
    pub booking: BookingClient<Channel>,
    /// Longest time a unary gRPC call may take.
    pub deadline: Duration,
}

/// The routes with their middleware.
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/bookings", post(create_booking))
        .route("/bookings/{id}", get(get_booking).delete(cancel_booking))
        .route("/sessions/{id}/availability", get(watch_availability))
        .with_state(state)
        // Only until the response headers: an SSE body may stream for hours.
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(5),
        ))
        .layer(
            TraceLayer::new_for_http()
                .on_response(DefaultOnResponse::new().level(Level::INFO))
                .make_span_with(|request: &Request<_>| {
                    let correlation_id = request
                        .headers()
                        .get(&CORRELATION_ID)
                        .and_then(|value| value.to_str().ok())
                        .unwrap_or("-");
                    tracing::info_span!(
                        "request",
                        method = %request.method(),
                        uri = %request.uri(),
                        correlation_id = %correlation_id,
                    )
                }),
        )
        .layer(PropagateRequestIdLayer::new(CORRELATION_ID))
        .layer(SetRequestIdLayer::new(CORRELATION_ID, MakeRequestUuid))
}

/// Body of `POST /bookings`.
#[derive(Debug, Clone, Deserialize)]
pub struct NewBookingDto {
    /// Session to book.
    pub session_id: String,
    /// Places, from 1 to 8.
    pub quantity: u32,
}

/// A booking as the public API returns it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookingDto {
    /// Identifier.
    pub id: String,
    /// Its session.
    pub session_id: String,
    /// Places.
    pub quantity: u32,
    /// `pending`, `paid`, `issued`, `expired` or `cancelled`.
    pub state: String,
    /// Total, in euro cents.
    pub total_cents: i64,
    /// End of the hold.
    pub expires_at: Option<DateTime<Utc>>,
}

impl From<BookingReply> for BookingDto {
    fn from(reply: BookingReply) -> Self {
        let state = match reply.state() {
            BookingState::Pending => "pending",
            BookingState::Paid => "paid",
            BookingState::Issued => "issued",
            BookingState::Expired => "expired",
            BookingState::Cancelled => "cancelled",
            BookingState::Unspecified => "unknown",
        };
        Self {
            expires_at: DateTime::from_timestamp(reply.expires_at_unix, 0),
            state: state.to_owned(),
            id: reply.id,
            session_id: reply.session_id,
            quantity: reply.quantity,
            total_cents: reply.total_cents,
        }
    }
}

/// `POST /bookings` with an `Idempotency-Key` header. Answers `201
/// Created` for a new booking and `200 OK` when the key was already used
/// (the original booking, untouched).
async fn create_booking(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<NewBookingDto>, JsonRejection>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<BookingDto>), ApiError> {
    let Json(body) = body.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let key = headers
        .get(&IDEMPOTENCY_KEY)
        .and_then(|value| value.to_str().ok())
        .filter(|key| !key.trim().is_empty())
        .ok_or_else(|| ApiError::BadRequest("the Idempotency-Key header is required".into()))?;

    let request = ReserveTicketsRequest {
        session_id: body.session_id,
        quantity: body.quantity,
        idempotency_key: key.to_owned(),
    };
    let reply = state
        .booking
        .clone()
        .reserve_tickets(grpc(request, &headers, Some(state.deadline)))
        .await?
        .into_inner();
    let status = if reply.replayed {
        StatusCode::OK
    } else {
        StatusCode::CREATED
    };
    let location = format!("/bookings/{}", reply.id);
    Ok((status, [(header::LOCATION, location)], Json(reply.into())))
}

/// `GET /bookings/{id}`.
async fn get_booking(
    State(state): State<AppState>,
    headers: HeaderMap,
    id: Result<Path<String>, PathRejection>,
) -> Result<Json<BookingDto>, ApiError> {
    let Path(booking_id) = id.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let reply = state
        .booking
        .clone()
        .get_booking(grpc(
            GetBookingRequest { booking_id },
            &headers,
            Some(state.deadline),
        ))
        .await?;
    Ok(Json(reply.into_inner().into()))
}

/// `DELETE /bookings/{id}`: cancels and gives the places back.
async fn cancel_booking(
    State(state): State<AppState>,
    headers: HeaderMap,
    id: Result<Path<String>, PathRejection>,
) -> Result<Json<BookingDto>, ApiError> {
    let Path(booking_id) = id.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let reply = state
        .booking
        .clone()
        .cancel_booking(grpc(
            CancelBookingRequest { booking_id },
            &headers,
            Some(state.deadline),
        ))
        .await?;
    Ok(Json(reply.into_inner().into()))
}

/// `GET /sessions/{id}/availability`: Server-Sent Events. Each gRPC
/// message becomes an `availability` event; a browser reads them with
/// `new EventSource(url)`.
async fn watch_availability(
    State(state): State<AppState>,
    headers: HeaderMap,
    id: Result<Path<String>, PathRejection>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, ApiError> {
    let Path(session_id) = id.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    // No deadline: the stream lives as long as the browser keeps it open.
    // When the browser leaves, Axum drops this stream, which drops the gRPC
    // stream, which cancels the call on the booking service.
    let changes = state
        .booking
        .clone()
        .watch_availability(grpc(
            WatchAvailabilityRequest { session_id },
            &headers,
            None,
        ))
        .await?
        .into_inner();
    let events = changes
        // An upstream error ends the stream; the browser reconnects.
        .map_while(Result::ok)
        .map(|availability| Ok(event(&availability)));
    Ok(Sse::new(events).keep_alive(KeepAlive::default()))
}

fn event(availability: &Availability) -> Event {
    Event::default().event("availability").data(
        serde_json::json!({
            "session_id": availability.session_id,
            "available": availability.available,
            "capacity": availability.capacity,
        })
        .to_string(),
    )
}

/// Wraps a message in a gRPC request with the correlation id as metadata
/// and, for unary calls, a deadline. Tonic sends the deadline as the
/// `grpc-timeout` header, so the server knows it too.
fn grpc<T>(message: T, headers: &HeaderMap, deadline: Option<Duration>) -> tonic::Request<T> {
    let mut request = tonic::Request::new(message);
    if let Some(deadline) = deadline {
        request.set_timeout(deadline);
    }
    if let Some(id) = headers
        .get(&CORRELATION_ID)
        .and_then(|value| value.to_str().ok())
        .and_then(|id| MetadataValue::try_from(id).ok())
    {
        request.metadata_mut().insert("x-correlation-id", id);
    }
    request
}
