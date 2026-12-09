//! OpenTelemetry traces over OTLP (OBS-2). Off unless `OTEL_EXPORTER_OTLP_ENDPOINT` is set; the
//! exporter reads the standard `OTEL_EXPORTER_OTLP_*` variables itself. The trace context crosses
//! the event log in message headers (W3C `traceparent`), see [`inject_headers`] and
//! [`set_parent_from_headers`].

use std::collections::HashMap;

use opentelemetry::global;
use opentelemetry::propagation::{Extractor, Injector, TextMapPropagator as _};
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::{SpanExporter, WithExportConfig as _};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::{SdkTracer, SdkTracerProvider};
use tracing_opentelemetry::OpenTelemetrySpanExt as _;

/// The traces path the HTTP exporter appends to a base endpoint.
const TRACES_PATH: &str = "/v1/traces";

/// The endpoint when it is set and not blank. It comes from the typed config (`otlp_endpoint`,
/// ENG-591), so a value in `.env` counts.
fn endpoint(configured: Option<&str>) -> Option<&str> {
    configured.map(str::trim).filter(|v| !v.is_empty())
}

/// The full traces URL: an explicit `with_endpoint` is used as is, so the path is added here the
/// way the exporter adds it to the environment variable.
fn traces_url(base: &str) -> String {
    if base.ends_with(TRACES_PATH) {
        base.to_owned()
    } else {
        format!("{}{TRACES_PATH}", base.trim_end_matches('/'))
    }
}

/// Owns the tracer provider; [`OtelGuard::shutdown`] flushes pending spans.
pub struct OtelGuard {
    provider: SdkTracerProvider,
}

impl OtelGuard {
    /// Flushes and stops the exporter.
    pub fn shutdown(self) {
        if let Err(e) = self.provider.shutdown() {
            tracing::warn!(error = %e, "otel shutdown failed");
        }
    }
}

/// Builds the OTLP (HTTP/protobuf) tracer for `service_name`, `None` when the endpoint is not set.
/// Also installs the W3C trace-context propagator.
pub fn init_tracer(
    service_name: &str,
    otlp_endpoint: Option<&str>,
) -> Result<Option<(OtelGuard, SdkTracer)>, String> {
    let Some(endpoint) = endpoint(otlp_endpoint) else {
        return Ok(None);
    };
    let exporter = SpanExporter::builder()
        .with_http()
        .with_endpoint(traces_url(endpoint))
        .build()
        .map_err(|e| e.to_string())?;
    let provider = SdkTracerProvider::builder()
        .with_batch_exporter(exporter)
        .with_resource(
            Resource::builder()
                .with_service_name(service_name.to_owned())
                .build(),
        )
        .build();
    global::set_text_map_propagator(TraceContextPropagator::new());
    global::set_tracer_provider(provider.clone());
    let tracer = provider.tracer(service_name.to_owned());
    Ok(Some((OtelGuard { provider }, tracer)))
}

struct Headers<'a>(&'a mut HashMap<String, String>);

impl Injector for Headers<'_> {
    fn set(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
}

struct HeadersRef<'a>(&'a HashMap<String, String>);

impl Extractor for HeadersRef<'_> {
    fn get(&self, key: &str) -> Option<&str> {
        self.0.get(key).map(String::as_str)
    }
    fn keys(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }
}

/// Writes the current span's trace context (`traceparent`, `tracestate`) into message headers.
pub fn inject_headers(headers: &mut HashMap<String, String>) {
    let cx = tracing::Span::current().context();
    TraceContextPropagator::new().inject_context(&cx, &mut Headers(headers));
}

/// Makes `span` a child of the trace context found in message headers (no-op when absent).
pub fn set_parent_from_headers(span: &tracing::Span, headers: &HashMap<String, String>) {
    let cx = TraceContextPropagator::new().extract(&HeadersRef(headers));
    // an error only means the span has no OTel layer behind it
    let _ = span.set_parent(cx);
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_comes_from_the_given_config() {
        assert_eq!(endpoint(None), None);
        assert_eq!(endpoint(Some("  ")), None);
        assert_eq!(
            endpoint(Some(" http://otel:4318 ")),
            Some("http://otel:4318")
        );
        assert_eq!(
            traces_url("http://otel:4318/"),
            "http://otel:4318/v1/traces"
        );
        assert_eq!(
            traces_url("http://otel:4318/v1/traces"),
            "http://otel:4318/v1/traces"
        );
        assert!(init_tracer("t", None).unwrap().is_none());
    }

    #[test]
    fn headers_round_trip_without_a_layer() {
        let mut h = HashMap::new();
        inject_headers(&mut h);
        // no OTel layer installed: nothing to propagate, and extract must not panic
        set_parent_from_headers(&tracing::Span::none(), &h);
        let mut h = HashMap::new();
        h.insert(
            "traceparent".to_owned(),
            "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01".to_owned(),
        );
        set_parent_from_headers(&tracing::Span::none(), &h);
    }
}
