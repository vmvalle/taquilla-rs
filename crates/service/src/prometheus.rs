//! Metrics in the Prometheus text format.
//!
//! The `metrics` crate is a facade, like SLF4J for logs: code anywhere calls
//! `metrics::counter!("name", "label" => value).increment(1)`, and the
//! recorder installed here aggregates it. `/metrics` renders the totals.
//!
//! Labels must have a **small, fixed** set of values: the route *template*
//! (`/bookings/{id}`), never the path with the id in it. Every distinct
//! label value is a new time series in Prometheus.

use std::time::Instant;

use axum::extract::{MatchedPath, Request};
use axum::middleware::Next;
use axum::response::Response;
use metrics_exporter_prometheus::{Matcher, PrometheusBuilder, PrometheusHandle};

/// Latency buckets, in seconds: from 5 ms to 5 s.
const LATENCY_BUCKETS: [f64; 10] = [0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0];

/// Installs the global recorder and returns the handle that renders it.
///
/// # Errors
/// If a recorder was already installed.
pub fn install() -> anyhow::Result<PrometheusHandle> {
    Ok(PrometheusBuilder::new()
        .set_buckets_for_metric(Matcher::Suffix("_seconds".into()), &LATENCY_BUCKETS)?
        .install_recorder()?)
}

/// Axum middleware: counts every request and measures its latency, by
/// method, route template and status.
pub async fn track(request: Request, next: Next) -> Response {
    let started = Instant::now();
    let method = request.method().to_string();
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or_else(|| "unmatched".to_owned(), |path| path.as_str().to_owned());
    let response = next.run(request).await;
    let status = response.status().as_u16().to_string();
    metrics::counter!("http_requests_total", "method" => method.clone(), "route" => route.clone(), "status" => status)
        .increment(1);
    metrics::histogram!("http_request_duration_seconds", "method" => method, "route" => route)
        .record(started.elapsed().as_secs_f64());
    response
}
