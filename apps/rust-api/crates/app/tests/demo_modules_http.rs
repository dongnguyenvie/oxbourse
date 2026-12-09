//! HTTP tests of the demo modules of RB-7 (safety, photos, chats, moderation, admin-moderation,
//! subscriptions): the auth / RBAC matrix of all operations and the success shapes and problem codes
//! of the member flows, on the real modules over a Postgres migrated by `oxb_bin_cli migrate`
//! (`TEST_DATABASE_URL`, skipped when unset), driven in process through tower `oneshot` (RB-7.9).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;

use admin_common::*;
use chrono::{Duration, Utc};
use oxb_infra_security::{AUDIENCE_MEMBER, Claims};
use oxb_kernel_testkit::{email, seed_session, seed_user};
use serde_json::{Value, json};

macro_rules! app {
    () => {
        match app_s3().await {
            Some(a) => a,
            None => {
                eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
                return;
            }
        }
    };
}

/// The shared harness app with an S3 bucket configured (uploads sign URLs offline).
async fn app_s3() -> Option<App> {
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    let pairs = [
        ("DATABASE_URL", url.as_str()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("SMTP_HOST", ""),
        ("S3_BUCKET", "test-bucket"),
        ("S3_ACCESS_KEY_ID", "test"),
        ("S3_SECRET_ACCESS_KEY", "test-secret"),
        ("S3_ENDPOINT", "http://127.0.0.1:9"),
        ("S3_FORCE_PATH_STYLE", "true"),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
    ];
    admin_common::app_with(&pairs).await
}

/// A member with a live session: (id, access token).
async fn member(a: &App) -> (String, String) {
    let db = &a.rt.deps.db;
    let id = seed_user(db, &email("demo")).await;
    let sid = seed_session(
        db,
        &id,
        &oxb_kernel_core::ids::new_string(),
        &oxb_kernel_core::ids::new_string(),
        Utc::now(),
    )
    .await;
    let t =
        a.rt.deps
            .tokens
            .issue(Claims::new(&id, &sid, AUDIENCE_MEMBER), Duration::hours(1))
            .unwrap();
    (id, t.value)
}

const U: &str = "00000000-0000-4000-8000-000000000001";

/// Every member operation of the five modules: (method, path, body).
fn member_ops() -> Vec<(&'static str, String, Option<Value>)> {
    vec![
        (
            "POST",
            "/v1/safety/blocks".into(),
            Some(json!({"userId": U})),
        ),
        (
            "POST",
            "/v1/safety/reports".into(),
            Some(json!({"userId": U, "reason": "SPAM_SCAM", "context": "PROFILE"})),
        ),
        ("GET", format!("/v1/members/{U}/photos"), None),
        ("GET", "/v1/photos".into(), None),
        (
            "POST",
            "/v1/photos/uploads".into(),
            Some(json!({"contentType": "image/jpeg", "sizeBytes": 1000})),
        ),
        (
            "POST",
            "/v1/photos".into(),
            Some(json!({"uploadId": U, "width": 10, "height": 10})),
        ),
        ("PUT", "/v1/photos/order".into(), Some(json!({"ids": []}))),
        ("DELETE", format!("/v1/photos/{U}"), None),
        ("GET", "/v1/conversations".into(), None),
        (
            "POST",
            "/v1/conversations".into(),
            Some(json!({"memberId": U})),
        ),
        ("GET", "/v1/conversations/unread-summary".into(), None),
        ("GET", format!("/v1/conversations/{U}"), None),
        ("GET", format!("/v1/conversations/{U}/messages"), None),
        (
            "POST",
            format!("/v1/conversations/{U}/messages"),
            Some(json!({"clientMessageId": "c1", "text": "hi"})),
        ),
        (
            "POST",
            format!("/v1/conversations/{U}/read"),
            Some(json!({"messageId": U})),
        ),
        (
            "POST",
            format!("/v1/conversations/{U}/typing"),
            Some(json!({"isTyping": true})),
        ),
        (
            "PUT",
            format!("/v1/conversations/{U}/viewing"),
            Some(json!({"viewing": true})),
        ),
        ("POST", format!("/v1/messages/{U}/unsend"), None),
        (
            "POST",
            "/v1/chat-uploads/photos".into(),
            Some(json!({"contentType": "image/jpeg", "sizeBytes": 1000})),
        ),
        ("GET", "/v1/moderation/notices".into(), None),
        (
            "POST",
            format!("/v1/moderation/notices/{U}/acknowledge"),
            None,
        ),
        ("GET", "/v1/subscriptions/products".into(), None),
        ("GET", "/v1/subscriptions/me".into(), None),
        (
            "POST",
            "/v1/subscriptions/app-store/purchases".into(),
            Some(json!({"signedTransaction": "x"})),
        ),
        (
            "POST",
            "/v1/subscriptions/play/purchases".into(),
            Some(json!({"productId": "p", "purchaseToken": "t"})),
        ),
        (
            "POST",
            "/v1/subscriptions/restore".into(),
            Some(json!({"store": "APP_STORE"})),
        ),
    ]
}

/// Every staff operation of `admin-moderation`: (method, path, body).
fn staff_ops() -> Vec<(&'static str, String, Option<Value>)> {
    let base = "/v1/admin/moderation";
    vec![
        ("GET", format!("{base}/appeals"), None),
        (
            "POST",
            format!("{base}/appeals/{U}/decide"),
            Some(json!({"decision": "UPHOLD", "note": "a long enough note"})),
        ),
        ("GET", format!("{base}/ban-entries"), None),
        (
            "POST",
            format!("{base}/ban-entries"),
            Some(
                json!({"kind": "EMAIL", "value": "a@b.test", "reason": "r", "note": "a long enough note"}),
            ),
        ),
        (
            "POST",
            format!("{base}/ban-entries/{U}/remove"),
            Some(json!({"note": "a long enough note"})),
        ),
        (
            "POST",
            format!("{base}/claims"),
            Some(json!({"type": "REPORT", "id": U})),
        ),
        (
            "POST",
            format!("{base}/claims/release"),
            Some(json!({"type": "REPORT", "id": U})),
        ),
        ("GET", format!("{base}/counts"), None),
        ("GET", format!("{base}/flags"), None),
        ("POST", format!("{base}/flags/{U}/dismiss"), None),
        ("GET", format!("{base}/reports"), None),
        ("GET", format!("{base}/reports/{U}"), None),
        (
            "POST",
            format!("{base}/reports/{U}/resolve"),
            Some(
                json!({"decision": "DISMISS", "dismissReason": "NO_ACTION", "note": "a long enough note"}),
            ),
        ),
        ("GET", format!("{base}/users/{U}/actions"), None),
        (
            "POST",
            format!("{base}/users/{U}/actions"),
            Some(json!({"type": "WARN", "reason": "r", "note": "a long enough note"})),
        ),
    ]
}

#[tokio::test]
async fn member_operations_refuse_a_missing_or_bad_token() {
    let a = app!();
    for (m, p, b) in member_ops() {
        // subscriptionProducts is the one public catalogue read; skip a 200 there
        let r = a.call(m, &p, None, b.clone()).await;
        if p == "/v1/subscriptions/products" {
            assert!(r.status == 200 || r.status == 401, "{m} {p}: {}", r.status);
            continue;
        }
        assert_eq!(r.status, 401, "{m} {p}: {:?}", r.body);
        assert_eq!(r.content_type, "application/problem+json", "{m} {p}");
        let r = a.call(m, &p, Some("not-a-token"), b).await;
        assert_eq!(r.status, 401, "{m} {p} bad token: {:?}", r.body);
    }
}

#[tokio::test]
async fn staff_operations_refuse_anonymous_and_member_tokens() {
    let a = app!();
    let (_, token) = member(&a).await;
    for (m, p, b) in staff_ops() {
        let r = a.call(m, &p, None, b.clone()).await;
        assert_eq!(r.status, 401, "{m} {p}: {:?}", r.body);
        let r = a.call(m, &p, Some(&token), b).await;
        assert_eq!(r.status, 401, "{m} {p} member token: {:?}", r.body);
    }
}

#[tokio::test]
async fn staff_operations_answer_an_admin() {
    let a = app!();
    let admin = a.staff("admin").await;
    for (m, p, b) in staff_ops() {
        let r = a.call(m, &p, Some(&admin.token), b).await;
        // never an auth refusal: the unknown ids answer 404 / 409 / 422 and the reads 200
        assert!(
            r.status != 401 && r.status != 403 && r.status < 500,
            "{m} {p}: {} {:?}",
            r.status,
            r.body
        );
    }
}

// ---- safety -------------------------------------------------------------------------------

#[tokio::test]
async fn block_and_report_a_member() {
    let a = app!();
    let (_me, t) = member(&a).await;
    let (other, _) = member(&a).await;
    let r = a
        .call(
            "POST",
            "/v1/safety/blocks",
            Some(&t),
            body(json!({"userId": other})),
        )
        .await;
    assert!(
        r.status == 200 || r.status == 201 || r.status == 204,
        "{:?}",
        r.body
    );
    // blocking twice is idempotent
    let r = a
        .call(
            "POST",
            "/v1/safety/blocks",
            Some(&t),
            body(json!({"userId": other})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    // oneself and a missing member are refused
    let r = a
        .call(
            "POST",
            "/v1/safety/blocks",
            Some(&t),
            body(json!({"userId": _me})),
        )
        .await;
    assert!(r.status == 400 || r.status == 422, "{:?}", r.body);
    let r = a
        .call(
            "POST",
            "/v1/safety/blocks",
            Some(&t),
            body(json!({"userId": U})),
        )
        .await;
    assert_eq!(r.status, 404, "{:?}", r.body);
    // a report
    let r = a
        .call(
            "POST",
            "/v1/safety/reports",
            Some(&t),
            body(json!({"userId": other, "reason": "SPAM_SCAM", "context": "PROFILE"})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    // a chat report without a conversation is accepted (no evidence); a conversation the pair
    // does not share is refused (SAF-12)
    let r = a
        .call(
            "POST",
            "/v1/safety/reports",
            Some(&t),
            body(json!({"userId": other, "reason": "HARASSMENT", "context": "CHAT"})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    let r = a
        .call(
            "POST",
            "/v1/safety/reports",
            Some(&t),
            body(json!({"userId": other, "reason": "HARASSMENT", "context": "CHAT", "conversationId": U})),
        )
        .await;
    assert!(r.status >= 400 && r.status < 500, "{:?}", r.body);
    assert!(r.body["code"].is_string());
    // an unknown reason fails validation
    let r = a
        .call(
            "POST",
            "/v1/safety/reports",
            Some(&t),
            body(json!({"userId": other, "reason": "NOPE", "context": "PROFILE"})),
        )
        .await;
    assert!(r.status == 400 || r.status == 422, "{:?}", r.body);
}

// ---- photos -------------------------------------------------------------------------------

#[tokio::test]
async fn photos_upload_gallery_reorder_delete() {
    let a = app!();
    let (me, t) = member(&a).await;
    let r = a.call("GET", "/v1/photos", Some(&t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        r.body["data"].as_array().map(|d| d.len()),
        Some(0),
        "{:?}",
        r.body
    );
    let r = a
        .call(
            "POST",
            "/v1/photos/uploads",
            Some(&t),
            body(json!({"contentType": "image/gif", "sizeBytes": 1000})),
        )
        .await;
    assert!(r.status == 400 || r.status == 422, "{:?}", r.body);
    let r = a
        .call(
            "POST",
            "/v1/photos/uploads",
            Some(&t),
            body(json!({"contentType": "image/jpeg", "sizeBytes": 1000})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    // confirming an upload that was never put is refused
    let r = a
        .call(
            "POST",
            "/v1/photos",
            Some(&t),
            body(json!({"uploadId": U, "width": 10, "height": 10})),
        )
        .await;
    assert!(r.status >= 400 && r.status < 500, "{:?}", r.body);
    let r = a
        .call(
            "PUT",
            "/v1/photos/order",
            Some(&t),
            body(json!({"ids": [U]})),
        )
        .await;
    assert!(r.status >= 400 && r.status < 500, "{:?}", r.body);
    let r = a
        .call("DELETE", &format!("/v1/photos/{U}"), Some(&t), None)
        .await;
    assert_eq!(r.status, 404, "{:?}", r.body);
    let r = a
        .call("GET", &format!("/v1/members/{me}/photos"), Some(&t), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
}

// ---- chats --------------------------------------------------------------------------------

#[tokio::test]
async fn chat_open_send_read_unsend() {
    let a = app!();
    let (_me, t) = member(&a).await;
    let (other, ot) = member(&a).await;
    let r = a
        .call(
            "POST",
            "/v1/conversations",
            Some(&t),
            body(json!({"memberId": other})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    let conv = r.body["id"]
        .as_str()
        .or(r.body["conversation"]["id"].as_str());
    let conv = conv
        .unwrap_or_else(|| panic!("no conversation id: {:?}", r.body))
        .to_owned();
    let path = format!("/v1/conversations/{conv}");
    let r = a
        .call(
            "POST",
            &format!("{path}/messages"),
            Some(&t),
            body(json!({"clientMessageId": "c-1", "text": "hello"})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    let msg = r.body["id"]
        .as_str()
        .or(r.body["message"]["id"].as_str())
        .unwrap_or_else(|| panic!("no message id: {:?}", r.body))
        .to_owned();
    // the same clientMessageId is idempotent
    let again = a
        .call(
            "POST",
            &format!("{path}/messages"),
            Some(&t),
            body(json!({"clientMessageId": "c-1", "text": "hello"})),
        )
        .await;
    assert!(again.status < 300, "{:?}", again.body);
    let r = a
        .call("GET", &format!("{path}/messages"), Some(&ot), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["data"].as_array().unwrap().len(), 1, "{:?}", r.body);
    let r = a
        .call("GET", "/v1/conversations/unread-summary", Some(&ot), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = a
        .call(
            "POST",
            &format!("{path}/read"),
            Some(&ot),
            body(json!({"messageId": msg})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    for (m, suffix, b) in [
        ("POST", "typing", json!({"isTyping": true})),
        ("PUT", "viewing", json!({"viewing": true})),
    ] {
        let r = a
            .call(m, &format!("{path}/{suffix}"), Some(&t), body(b))
            .await;
        assert!(r.status < 300, "{suffix}: {:?}", r.body);
    }
    // only the sender unsends
    let r = a
        .call(
            "POST",
            &format!("/v1/messages/{msg}/unsend"),
            Some(&ot),
            None,
        )
        .await;
    assert!(r.status >= 400 && r.status < 500, "{:?}", r.body);
    let r = a
        .call(
            "POST",
            &format!("/v1/messages/{msg}/unsend"),
            Some(&t),
            None,
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    // a stranger cannot read the conversation
    let (_, st) = member(&a).await;
    let r = a.call("GET", &path, Some(&st), None).await;
    assert_eq!(r.status, 404, "{:?}", r.body);
    let r = a.call("GET", "/v1/conversations", Some(&t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["data"].as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn chat_refusals() {
    let a = app!();
    let (me, t) = member(&a).await;
    let r = a
        .call(
            "POST",
            "/v1/conversations",
            Some(&t),
            body(json!({"memberId": me})),
        )
        .await;
    assert!(r.status >= 400 && r.status < 500, "{:?}", r.body);
    let r = a
        .call(
            "POST",
            "/v1/conversations",
            Some(&t),
            body(json!({"memberId": U})),
        )
        .await;
    assert_eq!(r.status, 404, "{:?}", r.body);
    let r = a
        .call("GET", &format!("/v1/conversations/{U}"), Some(&t), None)
        .await;
    assert_eq!(r.status, 404, "{:?}", r.body);
    let r = a
        .call(
            "POST",
            "/v1/chat-uploads/photos",
            Some(&t),
            body(json!({"contentType": "text/plain", "sizeBytes": 10})),
        )
        .await;
    assert!(r.status == 400 || r.status == 422, "{:?}", r.body);
    // a blocked pair cannot open a conversation
    let (other, _) = member(&a).await;
    let r = a
        .call(
            "POST",
            "/v1/safety/blocks",
            Some(&t),
            body(json!({"userId": other})),
        )
        .await;
    assert!(r.status < 300);
    let r = a
        .call(
            "POST",
            "/v1/conversations",
            Some(&t),
            body(json!({"memberId": other})),
        )
        .await;
    assert!(r.status >= 400 && r.status < 500, "{:?}", r.body);
}

// ---- moderation ---------------------------------------------------------------------------

#[tokio::test]
async fn moderate_a_member_and_read_notices() {
    let a = app!();
    let (target, tt) = member(&a).await;
    let admin = a.staff("admin").await;
    let moderator = a.staff("moderator").await;
    let path = format!("/v1/admin/moderation/users/{target}/actions");
    let r = a
        .call(
            "POST",
            &path,
            Some(&moderator.token),
            body(json!({"type": "WARN", "reason": "spam", "note": "first warning"})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    let r = a.call("GET", &path, Some(&moderator.token), None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        r.body["actions"].as_array().unwrap().len(),
        1,
        "{:?}",
        r.body
    );
    let r = a
        .call("GET", "/v1/moderation/notices", Some(&tt), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let notices = r.body["notices"].as_array().unwrap();
    assert_eq!(notices.len(), 1, "{:?}", r.body);
    let nid = notices[0]["id"].as_str().unwrap().to_owned();
    let r = a
        .call(
            "POST",
            &format!("/v1/moderation/notices/{nid}/acknowledge"),
            Some(&tt),
            None,
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    // unknown member, bad type
    let r = a
        .call(
            "POST",
            &format!("/v1/admin/moderation/users/{U}/actions"),
            Some(&admin.token),
            body(json!({"type": "WARN", "reason": "r", "note": "a long enough note"})),
        )
        .await;
    assert_eq!(r.status, 404, "{:?}", r.body);
    let r = a
        .call(
            "POST",
            &path,
            Some(&admin.token),
            body(json!({"type": "NOPE", "reason": "r", "note": "a long enough note"})),
        )
        .await;
    assert!(r.status == 400 || r.status == 422, "{:?}", r.body);
    // the queue counts and an empty ban list
    let r = a
        .call(
            "GET",
            "/v1/admin/moderation/counts",
            Some(&moderator.token),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = a
        .call(
            "GET",
            "/v1/admin/moderation/ban-entries",
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
}

#[tokio::test]
async fn ban_list_add_and_remove() {
    let a = app!();
    let admin = a.staff("admin").await;
    let value = email("banned");
    let r = a
        .call(
            "POST",
            "/v1/admin/moderation/ban-entries",
            Some(&admin.token),
            body(json!({"kind": "EMAIL", "value": value, "reason": "fraud", "note": "a long enough note"})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    let id = r.body["id"]
        .as_str()
        .or(r.body["entry"]["id"].as_str())
        .unwrap_or_else(|| panic!("no id: {:?}", r.body))
        .to_owned();
    let r = a
        .call(
            "POST",
            &format!("/v1/admin/moderation/ban-entries/{id}/remove"),
            Some(&admin.token),
            body(json!({"note": "added by mistake"})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    let r = a
        .call(
            "POST",
            "/v1/admin/moderation/ban-entries",
            Some(&admin.token),
            body(json!({"kind": "NOPE", "value": value, "reason": "r", "note": "a long enough note"})),
        )
        .await;
    assert!(r.status == 400 || r.status == 422, "{:?}", r.body);
}

// ---- subscriptions ------------------------------------------------------------------------

#[tokio::test]
async fn subscription_state_and_refusals() {
    let a = app!();
    let (_, t) = member(&a).await;
    let r = a
        .call("GET", "/v1/subscriptions/products", Some(&t), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = a.call("GET", "/v1/subscriptions/me", Some(&t), None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = a
        .call(
            "POST",
            "/v1/subscriptions/restore",
            Some(&t),
            body(json!({"store": "NOPE"})),
        )
        .await;
    assert!(r.status == 400 || r.status == 422, "{:?}", r.body);
    let r = a
        .call(
            "POST",
            "/v1/subscriptions/app-store/purchases",
            Some(&t),
            body(json!({"signedTransaction": "garbage"})),
        )
        .await;
    assert!(r.status >= 400 && r.status < 600, "{:?}", r.body);
    assert!(r.body["code"].is_string(), "{:?}", r.body);
}

#[tokio::test]
async fn a_moderator_cannot_write_the_ban_list() {
    let a = app!();
    let moderator = a.staff("moderator").await;
    let r = a
        .call(
            "POST",
            "/v1/admin/moderation/ban-entries",
            Some(&moderator.token),
            body(json!({"kind": "EMAIL", "value": "x@y.test", "reason": "r", "note": "a long enough note"})),
        )
        .await;
    assert_eq!(r.status, 403, "{:?}", r.body);
    assert_eq!(r.code(), "PERMISSION_REQUIRED");
}
