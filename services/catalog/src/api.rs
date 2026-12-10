//! Routes and handlers.

use std::time::Duration;

use axum::extract::rejection::{JsonRejection, PathRejection, QueryRejection};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderName, Request, StatusCode, header};
use axum::routing::get;
use axum::{Json, Router};
use taquilla_domain::ShowId;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::{DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::dto::{NewShowDto, Page, SearchParams, SessionDto, ShowDto};
use crate::error::ApiError;
use crate::repository::CatalogRepository;
use crate::state::AppState;

/// Header that identifies a request across services and logs. Generated
/// when the client does not send one, and always echoed in the response.
pub const CORRELATION_ID: HeaderName = HeaderName::from_static("x-correlation-id");

/// Default and maximum page sizes of `GET /shows`.
pub const DEFAULT_PAGE_SIZE: usize = 20;
/// See [`DEFAULT_PAGE_SIZE`].
pub const MAX_PAGE_SIZE: usize = 100;

/// The routes, without middleware.
///
/// Generic over the repository: `get(list_shows::<R>)` names the copy of
/// the handler compiled for this `R`.
pub fn router<R: CatalogRepository>(state: AppState<R>) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/shows", get(list_shows::<R>).post(create_show::<R>))
        .route("/shows/{id}", get(show_detail::<R>))
        .route("/shows/{id}/sessions", get(show_sessions::<R>))
        .with_state(state)
}

/// The routes wrapped in middleware. Each `.layer` wraps everything added
/// before it, so the **last** layer is the outermost: a request goes
/// through `SetRequestId` first and the handler last.
pub fn app<R: CatalogRepository>(state: AppState<R>) -> Router {
    router(state)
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

/// `GET /health`: the process is up.
async fn health() -> &'static str {
    "ok"
}

/// `GET /shows?q=&kind=&city=&page=&size=`: paged search.
async fn list_shows<R: CatalogRepository>(
    State(state): State<AppState<R>>,
    params: Result<Query<SearchParams>, QueryRejection>,
) -> Result<Json<Page<ShowDto>>, ApiError> {
    let Query(params) = params?;
    let filter = params.filter()?;
    let number = params.page.unwrap_or(0);
    let size = params
        .size
        .unwrap_or(DEFAULT_PAGE_SIZE)
        .clamp(1, MAX_PAGE_SIZE);

    let found = state.repo.search(&filter, number, size).await?;
    Ok(Json(Page {
        items: found.shows.into_iter().map(ShowDto::from).collect(),
        page: number,
        size,
        total: found.total,
    }))
}

/// `GET /shows/{id}`.
async fn show_detail<R: CatalogRepository>(
    State(state): State<AppState<R>>,
    id: Result<Path<ShowId>, PathRejection>,
) -> Result<Json<ShowDto>, ApiError> {
    let Path(id) = id.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let show = state.repo.find(id).await?.ok_or(ApiError::NotFound)?;
    Ok(Json(ShowDto::from(&show)))
}

/// `GET /shows/{id}/sessions`.
async fn show_sessions<R: CatalogRepository>(
    State(state): State<AppState<R>>,
    id: Result<Path<ShowId>, PathRejection>,
) -> Result<Json<Vec<SessionDto>>, ApiError> {
    let Path(id) = id.map_err(|rejection| ApiError::BadRequest(rejection.body_text()))?;
    let show = state.repo.find(id).await?.ok_or(ApiError::NotFound)?;
    Ok(Json(show.sessions.iter().map(SessionDto::from).collect()))
}

/// `POST /shows`: validates, assigns ids and publishes. Answers `201
/// Created` with the new show and its URL in `Location`.
async fn create_show<R: CatalogRepository>(
    State(state): State<AppState<R>>,
    body: Result<Json<NewShowDto>, JsonRejection>,
) -> Result<(StatusCode, [(HeaderName, String); 1], Json<ShowDto>), ApiError> {
    let Json(new_show) = body?;
    let show = new_show.into_show(state.clock.now())?;
    let created = ShowDto::from(&show);
    state.repo.publish(show).await?;
    let location = format!("/shows/{}", created.id);
    Ok((
        StatusCode::CREATED,
        [(header::LOCATION, location)],
        Json(created),
    ))
}
