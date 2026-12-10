//! gRPC status codes as HTTP responses.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use thiserror::Error;
use tonic::{Code, Status};

/// Why a gateway request failed.
#[derive(Debug, Error)]
pub enum ApiError {
    /// The request could not be read (400).
    #[error("{0}")]
    BadRequest(String),
    /// A downstream service answered with an error.
    #[error("{}", .0.message())]
    Upstream(Status),
}

/// Translates a gRPC code into an HTTP status. One table for the whole
/// gateway, so every route answers the same error in the same way.
///
/// | gRPC                  | HTTP |
/// |-----------------------|------|
/// | `NOT_FOUND`           | 404  |
/// | `INVALID_ARGUMENT`    | 422  |
/// | `RESOURCE_EXHAUSTED`  | 409  |
/// | `FAILED_PRECONDITION` | 409  |
/// | `UNAVAILABLE`         | 503  |
/// | `DEADLINE_EXCEEDED`   | 504  |
/// | anything else         | 500  |
#[must_use]
pub const fn http_status(code: Code) -> StatusCode {
    match code {
        Code::NotFound => StatusCode::NOT_FOUND,
        Code::InvalidArgument => StatusCode::UNPROCESSABLE_ENTITY,
        Code::ResourceExhausted | Code::FailedPrecondition => StatusCode::CONFLICT,
        Code::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
        Code::DeadlineExceeded => StatusCode::GATEWAY_TIMEOUT,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    }
}

impl From<Status> for ApiError {
    /// Allowed by the orphan rule: `ApiError` is ours.
    fn from(status: Status) -> Self {
        Self::Upstream(status)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, message.clone()),
            Self::Upstream(upstream) => {
                let status = http_status(upstream.code());
                if status.is_server_error() {
                    // The details stay in the log; the client gets the bare
                    // reason phrase.
                    tracing::error!(code = ?upstream.code(), message = upstream.message(), "upstream error");
                    (
                        status,
                        status.canonical_reason().unwrap_or("error").to_lowercase(),
                    )
                } else {
                    (status, upstream.message().to_owned())
                }
            }
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_the_codes_of_the_booking_service() {
        assert_eq!(http_status(Code::ResourceExhausted), StatusCode::CONFLICT);
        assert_eq!(http_status(Code::NotFound), StatusCode::NOT_FOUND);
        assert_eq!(
            http_status(Code::Unavailable),
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(
            http_status(Code::Unknown),
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}
