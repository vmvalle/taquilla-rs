//! Every error of the API, and how it becomes an HTTP response. One place,
//! like a Spring `@ControllerAdvice`.

use axum::Json;
use axum::extract::rejection::{JsonRejection, QueryRejection};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;
use taquilla_domain::PublishError;
use taquilla_domain::query::QueryError;
use thiserror::Error;

use crate::dto::InvalidShow;
use crate::repository::RepoError;

/// Why a request failed.
#[derive(Debug, Error)]
pub enum ApiError {
    /// The resource does not exist (404).
    #[error("not found")]
    NotFound,
    /// The request could not be read: bad JSON, bad query string (400).
    #[error("{0}")]
    BadRequest(String),
    /// The request was read but breaks a business rule (422).
    #[error("{0}")]
    Invalid(String),
    /// A bug or an unavailable dependency (500). The details are logged,
    /// never sent to the client.
    #[error("internal error")]
    Internal(#[source] anyhow::Error),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Internal(cause) => {
                tracing::error!(error = ?cause, "internal error");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        (status, Json(json!({ "error": self.to_string() }))).into_response()
    }
}

impl From<JsonRejection> for ApiError {
    /// Keeps Axum's distinction: JSON that does not parse is a 400, JSON
    /// that parses but does not fit the type (a missing field) is a 422.
    fn from(rejection: JsonRejection) -> Self {
        if rejection.status() == StatusCode::UNPROCESSABLE_ENTITY {
            Self::Invalid(rejection.body_text())
        } else {
            Self::BadRequest(rejection.body_text())
        }
    }
}

impl From<QueryRejection> for ApiError {
    fn from(rejection: QueryRejection) -> Self {
        Self::BadRequest(rejection.body_text())
    }
}

impl From<QueryError> for ApiError {
    fn from(error: QueryError) -> Self {
        Self::BadRequest(error.to_string())
    }
}

impl From<InvalidShow> for ApiError {
    fn from(error: InvalidShow) -> Self {
        Self::Invalid(error.to_string())
    }
}

impl From<PublishError> for ApiError {
    fn from(error: PublishError) -> Self {
        match error {
            PublishError::AlreadyExists(_) => Self::Internal(error.into()),
            PublishError::EmptyTitle | PublishError::EmptyCity => Self::Invalid(error.to_string()),
        }
    }
}

impl From<RepoError> for ApiError {
    fn from(error: RepoError) -> Self {
        match error {
            RepoError::Publish(error) => error.into(),
            RepoError::Unsupported(_) => Self::Invalid(error.to_string()),
            RepoError::Database(_) | RepoError::CorruptRow(_) | RepoError::Poisoned => {
                Self::Internal(error.into())
            }
        }
    }
}
