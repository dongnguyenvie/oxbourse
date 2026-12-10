//! HTTP checks of the spot operations on the booted app (memory drivers, a Postgres migrated by
//! `oxb_bin_cli migrate` through `TEST_DATABASE_URL`, skipped when unset): the consent guard on
//! bearer and API-key requests and on the compat user data sockets (spot and futures). Order
//! handling itself is covered by `spot_flows.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;

use std::sync::Arc;

use admin_common::*;
use axum::body::Body;
use axum::http::Request;
use chrono::{Duration, Utc};
use futures_util::StreamExt;
use oxb_infra_security::{AUDIENCE_MEMBER, Claims, hmac_sha256_hex};
use oxb_kernel_core::enums::ApiKeyScope;
use oxb_kernel_testkit::{email, isolated_db, seed_consent, seed_session, seed_user};
use oxb_mod_apikeys::app::{CreateApiKey, CreateApiKeyInput, UseCases as ApiKeys};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::{self, Message};
use tower::ServiceExt;

/// ACC-27, ACC-92: the order operations take their own caller extractor (bearer or signed,
/// XAP-7), which refuses a bearer member without the current consent like `MemberAuth` does.
#[tokio::test]
async fn spot_orders_need_the_current_consent() {
    let Some(a) = app().await else {
        eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
        return;
    };
    let db = &a.rt.deps.db;
    let id = seed_user(db, &email("spot-consent")).await;
    let session = seed_session(
        db,
        &id,
        &oxb_kernel_core::ids::new_string(),
        &oxb_kernel_core::ids::new_string(),
        Utc::now(),
    )
    .await;
    let token =
        a.rt.deps
            .tokens
            .issue(
                Claims::new(&id, &session, AUDIENCE_MEMBER),
                Duration::hours(1),
            )
            .unwrap()
            .value;

    let order = json!({
        "symbol": "BTCUSDT", "side": "BUY", "type": "LIMIT", "price": "1", "quantity": "1"
    });
    let one = "/v1/spot/orders/1".to_owned();
    let calls = [
        ("POST", "/v1/spot/orders", Some(order)),
        ("DELETE", one.as_str(), None),
        (
            "POST",
            "/v1/spot/orders/cancel-all",
            Some(json!({"symbol": "BTCUSDT"})),
        ),
    ];

    for (method, path, body) in &calls {
        let r = a.call(method, path, Some(&token), body.clone()).await;
        assert_eq!(
            (r.status, r.code()),
            (403, "CONSENT_REQUIRED"),
            "{method} {path}: {:?}",
            r.body
        );
    }

    // with the consent the same calls pass the guard
    seed_consent(db, &id).await;
    for (method, path, body) in &calls {
        let r = a.call(method, path, Some(&token), body.clone()).await;
        assert!(
            r.status != 401 && r.status != 403,
            "{method} {path}: {} {:?}",
            r.status,
            r.body
        );
    }
}

/// Sends a request with `headers` and no body; the status and the JSON answer.
async fn send(a: &App, method: &str, uri: &str, headers: &[(&str, &str)]) -> (u16, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        req = req.header(*name, *value);
    }
    let res = a
        .router
        .clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status().as_u16();
    let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// A `READ`+`TRADE` API key of `member`, made by the use case (no session needed).
async fn api_key_of(a: &App, member: &str) -> CreateApiKey {
    let deps = &a.rt.deps;
    ApiKeys::new(
        deps.db.clone(),
        deps.clock.clone(),
        deps.cipher.clone(),
        deps.cache.clone(),
        deps.ratelimit.clone(),
        deps.guards.clone(),
        Arc::new(oxb_app::adapters::ApikeysUsers::new(deps)),
    )
    .create_api_key(CreateApiKeyInput {
        member_id: member.parse().unwrap(),
        label: "consent".to_owned(),
        scopes: vec![ApiKeyScope::Read, ApiKeyScope::Trade],
        ip_allowlist: Vec::new(),
    })
    .await
    .unwrap()
}

/// ACC-27, XAP-7: an API key of a member without the current consent is refused on the native
/// signed surface (403 `CONSENT_REQUIRED`) and on both compat surfaces (their own error shape,
/// XAP-33), reads included.
#[tokio::test]
async fn api_key_requests_need_the_current_consent() {
    let Some(a) = app().await else {
        eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
        return;
    };
    let deps = &a.rt.deps;
    let id = seed_user(&deps.db, &email("key-consent")).await;
    let key = api_key_of(&a, &id).await;
    let api_key = key.key.api_key.as_str();
    let sign = |payload: String| hmac_sha256_hex(key.secret_key.as_bytes(), payload.as_bytes());

    // native: cancel an order that does not exist
    let order = "/v1/spot/orders/1".to_owned();
    let native = async |at: i64| {
        let signature = sign(format!("{at}DELETE{order}"));
        let at = at.to_string();
        let headers = [
            ("X-OXB-APIKEY", api_key),
            ("X-OXB-TIMESTAMP", at.as_str()),
            ("X-OXB-SIGNATURE", signature.as_str()),
        ];
        send(&a, "DELETE", &order, &headers).await
    };
    // compat: a signed read on the spot and on the futures surface
    let compat = async |path: &str, at: i64| {
        let query = format!("timestamp={at}");
        let uri = format!("{path}?{query}&signature={}", sign(query.clone()));
        send(&a, "GET", &uri, &[("X-OXB-APIKEY", api_key)]).await
    };
    // each request its own timestamp: a repeated signature is a replay (a compat signature
    // covers the query only, not the path)
    let now = Utc::now().timestamp_millis();

    let (status, body) = native(now).await;
    assert_eq!(
        (status, body["code"].as_str()),
        (403, Some("CONSENT_REQUIRED")),
        "{body}"
    );
    for (path, at) in [
        ("/api/v3/openOrders", now - 1),
        ("/fapi/v1/openOrders", now - 2),
    ] {
        let (status, body) = compat(path, at).await;
        assert_eq!(
            (status, body["code"].as_i64()),
            (401, Some(-2015)),
            "{path}: {body}"
        );
        assert!(
            body["msg"]
                .as_str()
                .unwrap()
                .starts_with("Consent required"),
            "{path}: {body}"
        );
    }

    // with the consent the same key passes
    seed_consent(&deps.db, &id).await;
    let (status, body) = native(now - 3).await;
    assert!(status != 401 && status != 403, "{status} {body}");
    for (path, at) in [
        ("/api/v3/openOrders", now - 4),
        ("/fapi/v1/openOrders", now - 5),
    ] {
        let (status, body) = compat(path, at).await;
        assert_eq!(status, 200, "{path}: {body}");
    }
}

/// ACC-27, XAP-35, XAP-37: publishing a new Terms version closes the open user data sockets of a
/// member who has not accepted it (1008 with the compat consent message), and refuses new ones.
#[tokio::test]
async fn compat_sockets_close_when_the_consent_goes_stale() {
    // its own database: publishing a version makes every other member's consent stale
    let Some(own) = isolated_db().await else {
        eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
        return;
    };
    let a = app_with(&[
        ("DATABASE_URL", own.url()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ("SMTP_HOST", ""),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
    ])
    .await
    .unwrap();
    let db = &a.rt.deps.db;
    let id = seed_user(db, &email("socket-consent")).await;
    seed_consent(db, &id).await;
    let key = api_key_of(&a, &id).await;
    let header = [("X-OXB-APIKEY", key.key.api_key.as_str())];

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = a.router.clone();
    let server = tokio::spawn(async move { axum::serve(listener, router).await });

    let mut sockets = Vec::new();
    for (create, socket) in [
        ("/api/v3/userDataStream", "ws"),
        ("/fapi/v1/listenKey", "fapi/ws"),
    ] {
        let (status, body) = send(&a, "POST", create, &header).await;
        assert_eq!(status, 200, "{create}: {body}");
        let url = format!(
            "ws://{addr}/{socket}/{}",
            body["listenKey"].as_str().unwrap()
        );
        let (ws, _) = tokio_tungstenite::connect_async(url.as_str())
            .await
            .unwrap();
        sockets.push((url, ws));
    }

    let admin = a.staff("admin").await;
    let r = a
        .call(
            "POST",
            "/v1/admin/legal-documents",
            Some(&admin.token),
            Some(json!({"type": "TERMS", "locale": "en", "version": "2", "content": "# Terms"})),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);

    for (url, mut ws) in sockets {
        let frame = tokio::time::timeout(std::time::Duration::from_secs(10), async {
            loop {
                match ws.next().await {
                    Some(Ok(Message::Close(frame))) => return frame,
                    Some(Ok(_)) => {}
                    other => panic!("{url}: ended without a close frame: {other:?}"),
                }
            }
        })
        .await
        .unwrap_or_else(|_| panic!("{url}: still open"))
        .expect("a close frame with a code");
        assert_eq!(u16::from(frame.code), 1008, "{url}");
        assert!(
            frame.reason.starts_with("Consent required"),
            "{url}: {}",
            frame.reason
        );
        match tokio_tungstenite::connect_async(url.as_str()).await {
            Err(tungstenite::Error::Http(res)) => assert_eq!(res.status(), 401, "{url}"),
            other => panic!("{url}: expected a 401, got {:?}", other.map(|_| ())),
        }
    }

    server.abort();
    own.drop_database().await;
}
