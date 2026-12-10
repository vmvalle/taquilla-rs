//! The tickets REST API: list the tickets of a booking, draw a ticket's QR
//! and validate a ticket at the door.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use qrcode::QrCode;
use qrcode::render::svg;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::signing::SigningKeys;

/// What every handler needs.
#[derive(Clone)]
pub struct AppState {
    pool: PgPool,
    keys: Arc<SigningKeys>,
}

impl std::fmt::Debug for AppState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState")
            .field("keys", &self.keys)
            .finish_non_exhaustive()
    }
}

impl AppState {
    /// State over a pool and the signing keys.
    #[must_use]
    pub fn new(pool: PgPool, keys: SigningKeys) -> Self {
        Self {
            pool,
            keys: Arc::new(keys),
        }
    }
}

/// The router.
pub fn app(state: AppState) -> Router {
    Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/bookings/{id}/tickets", get(list))
        .route("/tickets/{id}/qr.svg", get(qr))
        .route("/tickets/validate", post(validate))
        .with_state(state)
}

/// A ticket as the buyer sees it.
#[derive(Debug, Serialize)]
pub struct TicketDto {
    /// Ticket id.
    pub id: Uuid,
    /// 1, 2, ... within the booking.
    pub position: i32,
    /// What the QR contains.
    pub code: String,
    /// When it was used at the door, if it was.
    pub used_at: Option<DateTime<Utc>>,
}

async fn list(
    State(state): State<AppState>,
    Path(booking): Path<Uuid>,
) -> Result<Json<Vec<TicketDto>>, ApiError> {
    let rows = sqlx::query!(
        "select id, position, used_at from tickets where booking_id = $1 order by position",
        booking
    )
    .fetch_all(&state.pool)
    .await?;
    if rows.is_empty() {
        return Err(ApiError::NotFound);
    }
    Ok(Json(
        rows.into_iter()
            .map(|row| TicketDto {
                id: row.id,
                position: row.position,
                code: state.keys.sign(row.id),
                used_at: row.used_at,
            })
            .collect(),
    ))
}

async fn qr(State(state): State<AppState>, Path(ticket): Path<Uuid>) -> Result<Response, ApiError> {
    let exists = sqlx::query_scalar!(
        r#"select exists (select 1 from tickets where id = $1) as "exists!""#,
        ticket
    )
    .fetch_one(&state.pool)
    .await?;
    if !exists {
        return Err(ApiError::NotFound);
    }
    let code = QrCode::new(state.keys.sign(ticket)).map_err(|_| ApiError::Internal)?;
    let image = code
        .render::<svg::Color<'_>>()
        .min_dimensions(240, 240)
        .build();
    Ok(([(header::CONTENT_TYPE, "image/svg+xml")], image).into_response())
}

/// Body of `POST /tickets/validate`.
#[derive(Debug, Deserialize)]
pub struct ValidateRequest {
    /// The code read from the QR.
    pub code: String,
}

/// A ticket let in.
#[derive(Debug, Serialize)]
pub struct Admitted {
    /// The ticket.
    pub ticket_id: Uuid,
    /// Its booking.
    pub booking_id: Uuid,
    /// The session it is for.
    pub session_id: Uuid,
}

/// Lets a ticket in **once**.
///
/// First the signature, without touching the database: a forged code never
/// costs a query. Then one atomic `update ... where used_at is null`: if two
/// doors scan the same ticket at the same moment, only one update matches.
#[tracing::instrument(skip_all, fields(ticket_id))]
async fn validate(
    State(state): State<AppState>,
    Json(request): Json<ValidateRequest>,
) -> Result<Json<Admitted>, ApiError> {
    let ticket = state.keys.verify(&request.code).map_err(|error| {
        tracing::warn!(%error, "invalid ticket code");
        metrics::counter!("taquilla_door_scans_total", "result" => "forged").increment(1);
        ApiError::Forbidden
    })?;
    tracing::Span::current().record("ticket_id", tracing::field::display(ticket));
    let admitted = sqlx::query!(
        "update tickets set used_at = now()
          where id = $1 and used_at is null
      returning booking_id, session_id",
        ticket
    )
    .fetch_optional(&state.pool)
    .await?;
    if let Some(row) = admitted {
        metrics::counter!("taquilla_door_scans_total", "result" => "admitted").increment(1);
        return Ok(Json(Admitted {
            ticket_id: ticket,
            booking_id: row.booking_id,
            session_id: row.session_id,
        }));
    }
    // Genuine code but no match: used already, or not in this database.
    let known = sqlx::query_scalar!(
        r#"select exists (select 1 from tickets where id = $1) as "exists!""#,
        ticket
    )
    .fetch_one(&state.pool)
    .await?;
    metrics::counter!("taquilla_door_scans_total", "result" => if known { "already_used" } else { "unknown" })
        .increment(1);
    Err(if known {
        ApiError::AlreadyUsed
    } else {
        ApiError::NotFound
    })
}

/// Errors of the API.
#[derive(Debug)]
pub enum ApiError {
    /// 404.
    NotFound,
    /// 403: the code is not genuine.
    Forbidden,
    /// 409: the ticket was used already.
    AlreadyUsed,
    /// 500, without details.
    Internal,
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        tracing::error!(%error, "tickets database error");
        Self::Internal
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::NotFound => (StatusCode::NOT_FOUND, "ticket not found"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "invalid ticket"),
            Self::AlreadyUsed => (StatusCode::CONFLICT, "ticket already used"),
            Self::Internal => (StatusCode::INTERNAL_SERVER_ERROR, "internal error"),
        };
        (status, Json(serde_json::json!({ "error": message }))).into_response()
    }
}
