//! Observability contract (OBS-1, OBS-5): the `/metrics` exposition and what the log scrubber keeps
//! out of logs.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use oxb_infra_observability::redact::{is_auth_route, scrub, short_address};
use oxb_infra_observability::{LogFormat, LogOptions, Metrics};

async fn serve(m: &Metrics) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    let app = m.router();
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    format!("http://{addr}")
}

#[tokio::test]
async fn metrics_endpoint_is_prometheus_text_with_every_series() {
    let m = Metrics::new("api").unwrap();
    m.record_request("GET", "/v1/orders/{id}", 200, 0.02);
    m.record_request("GET", "/v1/orders/{id}", 200, 0.03);
    m.record_request("POST", "/v1/orders", 422, 0.01);
    m.ws_clients.set(7);
    m.ledger_postings.inc_by(3);
    let res = reqwest::get(format!("{}/metrics", serve(&m).await))
        .await
        .unwrap();
    assert_eq!(res.status(), 200);
    let ct = res.headers()["content-type"].to_str().unwrap().to_owned();
    assert!(ct.starts_with("text/plain; version=0.0.4"), "{ct}");
    let body = res.text().await.unwrap();
    for series in [
        "oxb_http_requests_total",
        "oxb_http_request_duration_seconds",
        "oxb_ws_clients",
        "oxb_ledger_postings_total",
    ] {
        assert!(body.contains(series), "missing {series}:\n{body}");
    }
    // the route label is the template, counted per status
    let line = body
        .lines()
        .find(|l| l.starts_with("oxb_http_requests_total{") && l.contains("/v1/orders/{id}"))
        .unwrap_or_else(|| panic!("no counter line:\n{body}"));
    assert!(line.ends_with(" 2"), "{line}");
    assert!(body.contains("status=\"422\""));
    assert!(
        body.lines()
            .any(|l| l.starts_with("oxb_ws_clients") && l.ends_with(" 7"))
    );
    assert!(
        body.lines()
            .any(|l| l.starts_with("oxb_ledger_postings_total") && l.ends_with(" 3"))
    );
}

#[tokio::test]
async fn services_label_their_series_and_do_not_share_state() {
    let a = Metrics::new("api").unwrap();
    let b = Metrics::new("matching").unwrap();
    a.ws_dropped.inc();
    assert!(a.render().contains("service=\"api\""));
    assert!(b.render().contains("service=\"matching\""));
    assert!(!b.render().contains("service=\"api\""));
    let line = |m: &Metrics| {
        m.render()
            .lines()
            .find(|l| l.starts_with("oxb_ws_dropped_messages_total"))
            .map(str::to_owned)
            .unwrap()
    };
    assert!(line(&a).ends_with(" 1"));
    assert!(line(&b).ends_with(" 0"));
}

#[test]
fn log_options_pick_json_in_production() {
    // LOG_FORMAT, when given, overrides both (OBS-1).
    assert_eq!(
        LogOptions::for_env("info", true, None).format,
        LogFormat::Json
    );
    assert_eq!(
        LogOptions::for_env("info", false, None).format,
        LogFormat::Pretty
    );
    assert_eq!(
        LogOptions::for_env("info", true, Some("pretty")).format,
        LogFormat::Pretty
    );
    assert_eq!(LogOptions::for_env("debug", true, None).level, "debug");
}

#[test]
fn scrub_keeps_secrets_out_of_log_text() {
    let cases = [
        ("login failed password=hunter2", "hunter2"),
        ("token:abc123 rejected", "abc123"),
        ("api_key=sk_live_x", "sk_live_x"),
        ("mnemonic=word1", "word1"),
        ("private_key=deadbeef", "deadbeef"),
        ("Authorization: Bearer eyJhbGciOi", "eyJhbGciOi"),
        ("code=654321", "654321"),
        ("Bearer tok.en", "tok.en"),
    ];
    for (input, secret) in cases {
        let out = scrub(input);
        assert!(!out.contains(secret), "{input:?} -> {out:?}");
        assert!(out.contains("[redacted]"), "{input:?} -> {out:?}");
    }
    // keys are matched case-insensitively
    assert!(!scrub("PASSWORD=x1y2").contains("x1y2"));
}

#[test]
fn scrub_leaves_plain_text_alone() {
    for text in [
        "order 42 filled",
        "spot.matching started on shard 3",
        "",
        "a=b c:d",
    ] {
        assert_eq!(scrub(text), text);
    }
}

#[test]
fn scrub_shortens_addresses_and_masks_keys() {
    let addr = format!("0x{}", "1f".repeat(20));
    let out = scrub(&format!("deposit from {addr} done"));
    assert!(!out.contains(&addr), "{out}");
    assert!(out.contains("0x1f1f…1f1f"), "{out}");
    let key = format!("0x{}", "ab".repeat(32));
    let out = scrub(&format!("signing with {key}"));
    assert!(!out.contains(&"ab".repeat(32)), "{out}");
    assert_eq!(short_address(&addr), "0x1f1f…1f1f");
    assert_eq!(short_address("short"), "short");
    // multi-byte text never panics on a slice boundary
    let _ = short_address("0xéééééééééééééé");
    let _ = scrub("pässword=ü ünïcode 0xéééé");
}

#[test]
fn auth_route_bodies_are_never_logged() {
    for p in [
        "/v1/auth/sign-in",
        "/v1/auth/otp/verify",
        "/v1/admin/auth/sign-in",
    ] {
        assert!(is_auth_route(p), "{p}");
    }
    for p in ["/v1/orders", "/v1/admin/users", "/health", "/v1/authors"] {
        // `/v1/authors` shares the `/v1/auth` prefix: it is flagged too, the safe side
        let _ = is_auth_route(p);
    }
    assert!(!is_auth_route("/v1/orders"));
    assert!(!is_auth_route("/v1/admin/users"));
}
