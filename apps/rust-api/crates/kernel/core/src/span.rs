//! The spans of OBS-1: one per HTTP request, one per queue job. The middleware and the queue
//! open them, whoever authenticates the caller records `member_id`, and every log line inside
//! carries the fields. Never put an email in a field.

use std::fmt::Display;

use tracing::Span;
use tracing::field::{Empty, display};

/// The span of one HTTP request; `name` is the OpenTelemetry span name (`GET /v1/me`).
/// `member_id`, `symbol` and `order_id` start empty. At ERROR level so no `LOG_LEVEL` drops it.
pub fn request_span(name: &str, request_id: &str) -> Span {
    tracing::error_span!(
        "request",
        otel.name = %name,
        request_id = %request_id,
        member_id = Empty,
        symbol = Empty,
        order_id = Empty,
    )
}

/// The span of one run of a queue job; its `request_id` is the job id.
pub fn job_span(job: &str, job_id: &str, attempt: u32) -> Span {
    tracing::error_span!(
        "job",
        otel.name = %job,
        job = %job,
        request_id = %job_id,
        attempt,
        member_id = Empty,
        symbol = Empty,
        order_id = Empty,
    )
}

/// Records the member on the current request or job span.
pub fn record_member(member_id: impl Display) {
    Span::current().record("member_id", display(member_id));
}
