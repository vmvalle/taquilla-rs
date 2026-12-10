//! Logs and traces.
//!
//! - **Logs**: human-readable by default, one JSON object per line with
//!   `LOG_FORMAT=json` (what a log collector wants). Filtered by `RUST_LOG`.
//! - **Traces**: if `OTEL_EXPORTER_OTLP_ENDPOINT` is set, every `tracing`
//!   span is also exported to an OpenTelemetry collector (Jaeger in the
//!   `docker compose`), where a request can be followed with its timings.
//!
//! The fields of a span (`correlation_id`, `booking_id`...) are attached to
//! every log line written inside it, like Logback's MDC, but without a
//! thread-local: the span travels with the task across `.await`s and threads.

use opentelemetry::trace::TracerProvider as _;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::trace::SdkTracerProvider;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, fmt};

/// Keeps the trace exporter alive; [`Telemetry::shutdown`] sends the spans
/// still in its buffer before the process exits.
#[derive(Debug)]
pub struct Telemetry {
    provider: Option<SdkTracerProvider>,
}

impl Telemetry {
    /// Flushes and stops the trace exporter, if there is one.
    pub fn shutdown(self) {
        if let Some(provider) = self.provider
            && let Err(error) = provider.shutdown()
        {
            eprintln!("cannot flush the traces: {error}");
        }
    }
}

/// Installs the global subscriber for `service`.
///
/// # Errors
/// If the OTLP exporter cannot be built.
pub fn init(service: &'static str) -> anyhow::Result<Telemetry> {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    let json = std::env::var("LOG_FORMAT").is_ok_and(|format| format == "json");
    // `Option<Layer>` is itself a layer: `None` does nothing. That is how
    // a layer is switched on and off at run time without a `Box<dyn ..>`.
    let json_logs = json.then(|| {
        fmt::layer()
            .json()
            .with_current_span(true)
            .with_span_list(false)
    });
    let text_logs = (!json).then(fmt::layer);

    let provider = match std::env::var("OTEL_EXPORTER_OTLP_ENDPOINT") {
        Ok(_) => {
            // The exporter reads the endpoint from the same variable.
            let exporter = opentelemetry_otlp::SpanExporter::builder()
                .with_tonic()
                .build()?;
            Some(
                SdkTracerProvider::builder()
                    .with_batch_exporter(exporter)
                    .with_resource(Resource::builder().with_service_name(service).build())
                    .build(),
            )
        }
        Err(_) => None,
    };
    let traces = provider
        .as_ref()
        .map(|provider| tracing_opentelemetry::layer().with_tracer(provider.tracer(service)));

    tracing_subscriber::registry()
        .with(filter)
        .with(json_logs)
        .with(text_logs)
        .with(traces)
        .init();
    Ok(Telemetry { provider })
}
