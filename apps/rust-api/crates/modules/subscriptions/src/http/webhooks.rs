//! The store webhooks: no member auth and not in the OpenAPI document, so they are plain axum
//! routes on the module router (nested under `/v1`):
//! - `POST /webhooks/app-store`: App Store Server Notifications v2 (SUB-13), signed payload;
//! - `POST /webhooks/google-play`: Play Real-time Developer Notifications over Pub/Sub push
//!   (SUB-13), Google-signed Authorization JWT.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_http::HttpError;
use serde::Deserialize;

use crate::app::{PlayPush, UseCases};
use crate::domain::constants::WEBHOOK_BODY_MAX;

fn unauthorized() -> Response {
    HttpError(AppError::unauthenticated("unauthorized")).into_response()
}

fn malformed() -> Response {
    HttpError(AppError::bad_request(
        codes::BAD_REQUEST,
        "malformed message",
    ))
    .into_response()
}

fn empty_object() -> Response {
    (StatusCode::OK, axum::Json(serde_json::json!({}))).into_response()
}

fn is_invalid(e: &AppError) -> bool {
    e.code() == codes::INVALID_PURCHASE
}

#[derive(Debug, Deserialize)]
struct AppStoreBody {
    #[serde(default, rename = "signedPayload")]
    signed_payload: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PushMessage {
    #[serde(default)]
    data: String,
    #[serde(default)]
    message_id: String,
}

#[derive(Debug, Deserialize)]
struct PubSubPush {
    message: Option<PushMessage>,
}

pub(super) async fn app_store(State(cases): State<Arc<UseCases>>, body: Bytes) -> Response {
    let raw = &body[..body.len().min(WEBHOOK_BODY_MAX)];
    let Ok(b) = serde_json::from_slice::<AppStoreBody>(raw) else {
        return unauthorized();
    };
    if b.signed_payload.is_empty() {
        return unauthorized();
    }
    match cases.handle_app_store_notification(&b.signed_payload).await {
        Ok(()) => empty_object(),
        Err(e) if is_invalid(&e) => unauthorized(),
        Err(e) => HttpError(e).into_response(),
    }
}

pub(super) async fn google_play(
    State(cases): State<Arc<UseCases>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let auth = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if !cases.verify_play_push(auth).await {
        return unauthorized();
    }
    let raw = &body[..body.len().min(WEBHOOK_BODY_MAX)];
    let Ok(b) = serde_json::from_slice::<PubSubPush>(raw) else {
        return malformed();
    };
    // An envelope without a message is an empty (invalid) push.
    let push = b.message.map_or_else(PlayPush::default, |m| PlayPush {
        message_id: m.message_id,
        data: m.data,
    });
    match cases.handle_play_push(&push).await {
        Ok(()) => empty_object(),
        Err(e) if is_invalid(&e) => malformed(),
        Err(e) => HttpError(e).into_response(),
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde_json::json;

    use crate::app::testing::*;
    use crate::http::testcall::on;

    #[tokio::test]
    async fn app_store_webhook() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.user();
        let post = |body| on(&h, "POST", "/v1/webhooks/app-store", None, Some(body));
        // Bad JSON (a body that is not an object), an empty or a forged signedPayload.
        assert_eq!(post(json!([1])).await.0, 401);
        assert_eq!(post(json!({})).await.0, 401);
        assert_eq!(post(json!({"signedPayload": ""})).await.0, 401);
        assert_eq!(post(json!({"signedPayload": "forged"})).await.0, 401);
        // A verified notification is applied once and answers {}.
        h.app_purchase("s1", h.subscription("o1", "bp_premium_1m", &u));
        h.app_notification("p1", "n1", "SUBSCRIBED", "", "s1");
        let (status, body) = post(json!({"signedPayload": "p1"})).await;
        assert_eq!((status, body), (200, json!({})));
        assert_eq!(h.repo.tx_of("APP_STORE", "o1").unwrap().user_id, u);
        h.repo.state().txs[0].status = "EXPIRED".into();
        assert_eq!(post(json!({"signedPayload": "p1"})).await.0, 200);
        assert_eq!(h.repo.tx_of("APP_STORE", "o1").unwrap().status, "EXPIRED");
        assert_eq!(h.repo.state().notes.len(), 1);
        // The store down is a 503, not an auth failure.
        h.app.set_unavailable(true);
        assert_eq!(post(json!({"signedPayload": "p1"})).await.0, 503);
    }

    #[tokio::test]
    async fn google_play_webhook() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.user();
        h.play.allow_push_token("good");
        let data = |v: serde_json::Value| STANDARD.encode(v.to_string());
        let post = |auth: Option<&'static str>, body: serde_json::Value| {
            let h = &h;
            async move {
                use tower::ServiceExt;
                let (router, _) = oxb_kernel_http::OpenApiRouter::new()
                    .nest("/v1", crate::http::router(h.cases.clone()))
                    .split_for_parts();
                let mut req = axum::http::Request::builder()
                    .method("POST")
                    .uri("/v1/webhooks/google-play")
                    .header("content-type", "application/json");
                if let Some(a) = auth {
                    req = req.header("authorization", a);
                }
                let res = router
                    .oneshot(req.body(axum::body::Body::from(body.to_string())).unwrap())
                    .await
                    .unwrap();
                let status = res.status().as_u16();
                let bytes = axum::body::to_bytes(res.into_body(), usize::MAX)
                    .await
                    .unwrap();
                (
                    status,
                    serde_json::from_slice::<serde_json::Value>(&bytes).unwrap_or_default(),
                )
            }
        };
        let message = |id: &str, d: String| json!({"message": {"messageId": id, "data": d}});
        let note = json!({
            "packageName": PACKAGE,
            "subscriptionNotification": {"notificationType": 4, "purchaseToken": "t1"}
        });
        // No valid push JWT.
        assert_eq!(post(None, message("m1", data(note.clone()))).await.0, 401);
        assert_eq!(
            post(Some("Bearer bad"), message("m1", data(note.clone())))
                .await
                .0,
            401
        );
        // A bad envelope or data: 400 malformed message.
        let bad = Some("Bearer good");
        let (s, b) = post(bad, json!([1])).await;
        assert_eq!((s, b["code"].as_str()), (400, Some("BAD_REQUEST")));
        assert_eq!(post(bad, json!({})).await.0, 400);
        assert_eq!(post(bad, message("m1", "%%%".into())).await.0, 400);
        assert_eq!(
            post(bad, message("m1", STANDARD.encode("nope"))).await.0,
            400
        );
        // A verified push is applied once and answers {}.
        h.play_purchase(h.subscription("t1", "bp_premium_1m", &u));
        let (s, b) = post(bad, message("m1", data(note.clone()))).await;
        assert_eq!((s, b), (200, json!({})));
        assert_eq!(h.repo.tx_of("PLAY_STORE", "t1").unwrap().user_id, u);
        assert!(h.play.is_acknowledged("bp_premium_1m", "t1"));
        h.repo.state().txs[0].status = "EXPIRED".into();
        assert_eq!(post(bad, message("m1", data(note))).await.0, 200);
        assert_eq!(h.repo.tx_of("PLAY_STORE", "t1").unwrap().status, "EXPIRED");
    }
}
