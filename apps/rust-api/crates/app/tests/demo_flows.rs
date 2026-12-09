//! Flows, jobs, events and the store webhooks of the demo modules on the booted modules (RB-7.10):
//! chat send → outbox → relay, unsend and the retention job, moderation actions (suspension jobs,
//! claims sweep, ban), the subscriptions flows on the `fake` store drivers (verify, App Store and
//! Google Play webhooks, expiry sweep, reconcile) and the outbox topics written in the use case
//! transaction. Postgres from `TEST_DATABASE_URL` (migrated by `oxb_bin_cli migrate`, skipped when
//! unset); the queue workers and the events relay run in process on the memory queue.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;

use std::sync::Arc;
use std::time::Duration;

use admin_common::*;
use axum::body::Body;
use axum::http::{Request, header};
use base64::Engine;
use chrono::{Duration as Dur, Utc};
use oxb_app::adapters::SubscriptionsUsers;
use oxb_app::{Runtime, modules};
use oxb_infra_events::Relay;
use oxb_infra_events::register_sweep;
use oxb_infra_queue::{EnqueueOptions, JobRegistry, Queue, WorkerConfig, Workers};
use oxb_infra_security::{AUDIENCE_MEMBER, Claims};
use oxb_infra_storeverify::fake::{FakeAppStore, FakeGooglePlay};
use oxb_infra_storeverify::{AppNotification, AppTransaction, Stores, Subscription};
use oxb_kernel_config::{Config, Vars};
use oxb_kernel_core::enums::{StoreEnvironment, StoreTransactionStatus};
use oxb_kernel_http::{HttpSettings, Readiness};
use oxb_kernel_testkit::{email, seed_session, seed_user};
use oxb_mod_subscriptions::{Consumers, SubscriptionsModule};
use serde_json::{Value, json};
use tower::ServiceExt;

const PKG: &str = "com.test.app";

struct Flow {
    a: App,
    apple: Arc<FakeAppStore>,
    play: Arc<FakeGooglePlay>,
    _workers: Workers,
}

async fn flow() -> Option<Flow> {
    let url = std::env::var("TEST_DATABASE_URL").ok()?;
    let _ = tracing_subscriber::fmt()
        .with_test_writer()
        .with_env_filter("warn")
        .try_init();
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
    let cfg = Config::from_vars(&Vars::from_pairs(pairs)).unwrap();
    let rt = Runtime::build(cfg).await.unwrap();
    let apple = Arc::new(FakeAppStore::new());
    let play = Arc::new(FakeGooglePlay::new(PKG));
    let mut mods = modules::build(&rt.deps).unwrap();
    let pos = mods
        .iter()
        .position(|m| m.name() == "subscriptions")
        .unwrap();
    mods[pos] = Box::new(SubscriptionsModule::new(
        &rt.deps,
        Stores {
            app_store: apple.clone(),
            google_play: play.clone(),
        },
        Consumers {
            accounts: Arc::new(SubscriptionsUsers::new(&rt.deps)),
        },
    ));
    let settings = HttpSettings::from_config(&rt.deps.config);
    let routers = mods.iter().map(|m| m.router()).collect();
    let (router, _) = oxb_kernel_http::build(&settings, routers, &Readiness::new(vec![]));
    let mut registry = JobRegistry::new();
    for m in &mods {
        m.jobs(&mut registry, &*rt.outbox).unwrap();
    }
    register_sweep(
        &mut registry,
        Arc::clone(&rt.outbox),
        Arc::clone(&rt.deps.clock),
    )
    .unwrap();
    let workers = rt
        .queue
        .start(
            registry,
            WorkerConfig {
                concurrency: 4,
                shutdown_timeout: Duration::from_secs(2),
            },
        )
        .unwrap();
    std::mem::forget(Relay::new(Arc::clone(&rt.outbox), Duration::from_millis(100)).start());
    std::mem::forget(mods);
    Some(Flow {
        a: App { router, rt },
        apple,
        play,
        _workers: workers,
    })
}

macro_rules! flow {
    () => {
        match flow().await {
            Some(f) => f,
            None => {
                eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
                return;
            }
        }
    };
}

async fn member(a: &App) -> (String, String) {
    let db = &a.rt.deps.db;
    let id = seed_user(db, &email("flow")).await;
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
            .issue(
                Claims::new(&id, &sid, AUDIENCE_MEMBER),
                chrono::Duration::hours(1),
            )
            .unwrap();
    (id, t.value)
}

/// A plain request with extra headers (the webhooks have no token).
async fn raw(a: &App, path: &str, headers: &[(&str, &str)], body: Value) -> (u16, Value) {
    let mut req = Request::builder()
        .method("POST")
        .uri(path)
        .header("x-forwarded-for", "203.0.113.9")
        .header(header::CONTENT_TYPE, "application/json");
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let resp = a
        .router
        .clone()
        .oneshot(req.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = resp.status().as_u16();
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 20)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn count(a: &App, sql: &str, bind: &str) -> i64 {
    sqlx::query_scalar(sql)
        .bind(bind)
        .fetch_one(a.pool())
        .await
        .unwrap()
}

/// Polls `f` until it is true (the workers and the relay run in the background).
async fn until<F, Fut>(what: &str, f: F)
where
    F: Fn() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    for _ in 0..100 {
        if f().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("timed out waiting for: {what}");
}

async fn run_job(a: &App, name: &str, payload: Value) {
    a.rt.queue
        .enqueue(name, payload, EnqueueOptions::default())
        .await
        .unwrap();
}

// ---- chats ----------------------------------------------------------------------------------

#[tokio::test]
async fn chat_send_writes_the_event_in_the_transaction_and_the_relay_delivers_it() {
    let f = flow!();
    let a = &f.a;
    let (_me, t) = member(a).await;
    let (other, _ot) = member(a).await;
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
        .or(r.body["conversation"]["id"].as_str())
        .unwrap()
        .to_owned();
    let r = a
        .call(
            "POST",
            &format!("/v1/conversations/{conv}/messages"),
            Some(&t),
            body(json!({"clientMessageId": "f-1", "text": "ping"})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    let msg = r.body["id"]
        .as_str()
        .or(r.body["message"]["id"].as_str())
        .unwrap()
        .to_owned();
    // The topics are in the outbox, written with the message (CHA events, ENG-588).
    let sql = "SELECT count(*) FROM outbox_events WHERE topic = $1 AND payload::text LIKE '%' || $2 || '%'";
    for topic in ["chats.conversationOpened"] {
        let n: i64 = sqlx::query_scalar(sql)
            .bind(topic)
            .bind(&conv)
            .fetch_one(a.pool())
            .await
            .unwrap();
        assert_eq!(n, 1, "{topic}");
    }
    let n: i64 = sqlx::query_scalar(sql)
        .bind("chats.messageSent")
        .bind(&msg)
        .fetch_one(a.pool())
        .await
        .unwrap();
    assert_eq!(n, 1, "chats.messageSent");
    // The same clientMessageId does not write a second event.
    let r = a
        .call(
            "POST",
            &format!("/v1/conversations/{conv}/messages"),
            Some(&t),
            body(json!({"clientMessageId": "f-1", "text": "ping"})),
        )
        .await;
    assert!(r.status < 300);
    let n: i64 = sqlx::query_scalar(sql)
        .bind("chats.messageSent")
        .bind(&msg)
        .fetch_one(a.pool())
        .await
        .unwrap();
    assert_eq!(n, 1, "idempotent send");
    // The relay hands the row to its listeners (relayed_at set).
    until("messageSent relayed", || async {
        let n: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM outbox_events WHERE topic = 'chats.messageSent' AND payload::text LIKE '%' || $1 || '%' AND relayed_at IS NOT NULL",
        )
        .bind(&msg)
        .fetch_one(a.pool())
        .await
        .unwrap();
        n == 1
    })
    .await;
    // Unsend: the content stays in the row until the retention job scrubs it.
    let r = a
        .call(
            "POST",
            &format!("/v1/messages/{msg}/unsend"),
            Some(&t),
            None,
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM messages WHERE id = $1::uuid AND unsent_at IS NOT NULL",
            &msg
        )
        .await,
        1
    );
}

#[tokio::test]
async fn retention_job_scrubs_old_unsent_messages_and_keeps_recent_ones() {
    let f = flow!();
    let a = &f.a;
    let (_me, t) = member(a).await;
    let (other, _ot) = member(a).await;
    let r = a
        .call(
            "POST",
            "/v1/conversations",
            Some(&t),
            body(json!({"memberId": other})),
        )
        .await;
    let conv = r.body["id"]
        .as_str()
        .or(r.body["conversation"]["id"].as_str())
        .unwrap()
        .to_owned();
    let mut ids = vec![];
    for n in 0..2 {
        let r = a
            .call(
                "POST",
                &format!("/v1/conversations/{conv}/messages"),
                Some(&t),
                body(json!({"clientMessageId": format!("r-{n}"), "text": "secret"})),
            )
            .await;
        let id = r.body["id"]
            .as_str()
            .or(r.body["message"]["id"].as_str())
            .unwrap()
            .to_owned();
        let r = a
            .call("POST", &format!("/v1/messages/{id}/unsend"), Some(&t), None)
            .await;
        assert!(r.status < 300, "{:?}", r.body);
        ids.push(id);
    }
    // The first was unsent 200 days ago (past CHA-93), the second just now.
    sqlx::query("UPDATE messages SET unsent_at = now() - interval '200 days' WHERE id = $1::uuid")
        .bind(&ids[0])
        .execute(a.pool())
        .await
        .unwrap();
    run_job(a, "housekeeping.chats-retention", json!({})).await;
    until("message scrubbed", || async {
        count(
            a,
            "SELECT count(*) FROM messages WHERE id = $1::uuid AND scrubbed_at IS NOT NULL AND text IS NULL",
            &ids[0],
        )
        .await
            == 1
    })
    .await;
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM messages WHERE id = $1::uuid AND scrubbed_at IS NULL",
            &ids[1]
        )
        .await,
        1,
        "a recent unsent message keeps its content"
    );
}

// ---- moderation -----------------------------------------------------------------------------

#[tokio::test]
async fn moderation_action_writes_its_event_and_suspension_jobs_end_it() {
    let f = flow!();
    let a = &f.a;
    let (target, _tt) = member(a).await;
    let admin = a.staff("admin").await;
    let path = format!("/v1/admin/moderation/users/{target}/actions");
    let r = a
        .call(
            "POST",
            &path,
            Some(&admin.token),
            body(json!({"type": "SUSPEND", "reason": "spam", "note": "suspended for a day", "days": 1})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM users WHERE id = $1::uuid AND status = 'SUSPENDED'",
            &target
        )
        .await,
        1
    );
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM outbox_events WHERE topic = 'moderation.actionTaken' AND payload::text LIKE '%' || $1 || '%'",
            &target
        )
        .await,
        1,
        "moderation.actionTaken is written with the action"
    );
    // The suspension is over: the sweep ends it (the end job was lost).
    sqlx::query(
        "UPDATE users SET suspended_until = now() - interval '1 minute' WHERE id = $1::uuid",
    )
    .bind(&target)
    .execute(a.pool())
    .await
    .unwrap();
    run_job(a, "moderation.sweep-suspension", json!({})).await;
    until("suspension ended", || async {
        count(
            a,
            "SELECT count(*) FROM users WHERE id = $1::uuid AND status = 'ACTIVE'",
            &target,
        )
        .await
            == 1
    })
    .await;
    // Running the sweep again changes nothing (idempotent).
    run_job(a, "moderation.sweep-suspension", json!({})).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM users WHERE id = $1::uuid AND status = 'ACTIVE'",
            &target
        )
        .await,
        1
    );
}

#[tokio::test]
async fn a_ban_ends_the_member_session() {
    let f = flow!();
    let a = &f.a;
    let (target, tt) = member(a).await;
    let admin = a.staff("admin").await;
    let r = a.call("GET", "/v1/conversations", Some(&tt), None).await;
    assert_eq!(r.status, 200);
    let r = a
        .call(
            "POST",
            &format!("/v1/admin/moderation/users/{target}/actions"),
            Some(&admin.token),
            body(json!({"type": "BAN", "reason": "fraud", "note": "banned for fraud"})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    let r = a.call("GET", "/v1/conversations", Some(&tt), None).await;
    assert!(
        r.status == 401 || r.status == 403,
        "a banned member's token is refused: {} {:?}",
        r.status,
        r.body
    );
}

#[tokio::test]
async fn sweep_claims_deletes_expired_claims_and_keeps_live_ones() {
    let f = flow!();
    let a = &f.a;
    let admin = a.staff("admin").await;
    let mut ids = vec![];
    for (n, expires) in ["-1 hour", "1 hour"].iter().enumerate() {
        let id = oxb_kernel_core::ids::new_string();
        sqlx::query(&format!(
            "INSERT INTO moderation_claims (id, item_type, item_id, moderator_id, expires_at, updated_at) \
             VALUES ($1::uuid, 'REPORT', $2::uuid, $3::uuid, now() + interval '{expires}', now())"
        ))
        .bind(&id)
        .bind(oxb_kernel_core::ids::new_string())
        .bind(&admin.id)
        .execute(a.pool())
        .await
        .unwrap_or_else(|e| panic!("claim {n}: {e}"));
        ids.push(id);
    }
    run_job(a, "moderation.sweep-claims", json!({})).await;
    until("expired claim swept", || async {
        count(
            a,
            "SELECT count(*) FROM moderation_claims WHERE id = $1::uuid",
            &ids[0],
        )
        .await
            == 0
    })
    .await;
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM moderation_claims WHERE id = $1::uuid",
            &ids[1]
        )
        .await,
        1
    );
}

// ---- subscriptions ----------------------------------------------------------------------------

fn sub(user: &str, original: &str, status: StoreTransactionStatus, ends: Dur) -> Subscription {
    let now = Utc::now();
    Subscription {
        product_id: "bp_premium_1m".into(),
        original_transaction_id: original.into(),
        transaction_id: format!("{original}-t1"),
        environment: StoreEnvironment::Sandbox,
        account_token: user.into(),
        purchased_at: now - Dur::days(1),
        expires_at: now + ends,
        auto_renew: true,
        status,
        grace_expires_at: None,
        revoked_at: None,
        is_trial: false,
        offer_type: None,
        payload: json!({}),
        linked_purchase_token: String::new(),
        acknowledged: false,
        pending: false,
    }
}

fn app_tx(user: &str, original: &str) -> AppTransaction {
    AppTransaction {
        transaction_id: format!("{original}-t1"),
        original_transaction_id: original.into(),
        product_id: "bp_premium_1m".into(),
        app_account_token: user.into(),
        environment: StoreEnvironment::Sandbox,
        purchase_date: Some(Utc::now()),
        expires_date: Some(Utc::now() + Dur::days(30)),
        revocation_date: None,
        offer_type: 0,
        offer_discount_type: String::new(),
        raw: json!({}),
    }
}

async fn plan(a: &App, token: &str) -> String {
    let r = a
        .call("GET", "/v1/subscriptions/me", Some(token), None)
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    r.body["subscription"]["plan"]
        .as_str()
        .unwrap_or_else(|| panic!("no plan: {:?}", r.body))
        .to_owned()
}

#[tokio::test]
async fn app_store_purchase_then_signed_notification_then_replay() {
    let f = flow!();
    let a = &f.a;
    let (user, t) = member(a).await;
    let (other, ot) = member(a).await;
    let orig = format!("orig-{}", oxb_kernel_core::ids::new_string());
    assert_eq!(plan(a, &t).await, "FREE");
    f.apple.add_transaction("signed-tx", app_tx(&user, &orig));
    f.apple.set_subscription(sub(
        &user,
        &orig,
        StoreTransactionStatus::Active,
        Dur::days(30),
    ));
    // Another member's token cannot claim the purchase (SUB-9).
    let r = a
        .call(
            "POST",
            "/v1/subscriptions/app-store/purchases",
            Some(&ot),
            body(json!({"signedTransaction": "signed-tx"})),
        )
        .await;
    assert_eq!(r.status, 409, "{:?}", r.body);
    assert_eq!(r.code(), "PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT");
    assert_eq!(plan(a, &ot).await, "FREE");
    let _ = other;
    // A signature the store does not know is refused.
    let r = a
        .call(
            "POST",
            "/v1/subscriptions/app-store/purchases",
            Some(&t),
            body(json!({"signedTransaction": "forged"})),
        )
        .await;
    assert_eq!(r.code(), "INVALID_PURCHASE", "{:?}", r.body);
    // The owner is granted the plan.
    let r = a
        .call(
            "POST",
            "/v1/subscriptions/app-store/purchases",
            Some(&t),
            body(json!({"signedTransaction": "signed-tx"})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    // The cached plan is dropped after the commit, on a spawned task: poll.
    until("plan granted", || async { plan(a, &t).await != "FREE" }).await;
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM outbox_events WHERE topic = 'subscriptions.started' AND payload::text LIKE '%' || $1 || '%'",
            &user
        )
        .await,
        1
    );
    // A signed EXPIRED notification ends it; a forged one is a 401; a replay is a no-op.
    f.apple.add_notification(
        "signed-note",
        AppNotification {
            notification_uuid: format!("n-{orig}"),
            r#type: "EXPIRED".into(),
            subtype: String::new(),
            signed_transaction_info: "signed-tx".into(),
            signed_renewal_info: String::new(),
            raw: json!({"notificationType": "EXPIRED"}),
        },
    );
    let (s, _) = raw(
        a,
        "/v1/webhooks/app-store",
        &[],
        json!({"signedPayload": "forged"}),
    )
    .await;
    assert_eq!(s, 401);
    let (s, _) = raw(a, "/v1/webhooks/app-store", &[], json!({})).await;
    assert_eq!(s, 401);
    f.apple.set_subscription(sub(
        &user,
        &orig,
        StoreTransactionStatus::Expired,
        -Dur::days(1),
    ));
    for _ in 0..2 {
        let (s, b) = raw(
            a,
            "/v1/webhooks/app-store",
            &[],
            json!({"signedPayload": "signed-note"}),
        )
        .await;
        assert_eq!(s, 200, "{b:?}");
    }
    until("plan ended", || async { plan(a, &t).await == "FREE" }).await;
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM store_notifications WHERE notification_id = $1",
            &format!("n-{orig}")
        )
        .await,
        1,
        "recorded once"
    );
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM outbox_events WHERE topic = 'subscriptions.ended' AND payload::text LIKE '%' || $1 || '%'",
            &user
        )
        .await,
        1
    );
}

#[tokio::test]
async fn google_play_purchase_acknowledges_and_the_push_expires_it() {
    let f = flow!();
    let a = &f.a;
    let (user, t) = member(a).await;
    let token = format!("tok-{}", oxb_kernel_core::ids::new_string());
    f.play.set_subscription(
        &token,
        sub(&user, &token, StoreTransactionStatus::Active, Dur::days(30)),
    );
    f.play.allow_push_token("push-ok");
    let r = a
        .call(
            "POST",
            "/v1/subscriptions/play/purchases",
            Some(&t),
            body(json!({"productId": "bp_premium_1m", "purchaseToken": token})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_ne!(plan(a, &t).await, "FREE");
    assert!(f.play.is_acknowledged("bp_premium_1m", &token));
    // An unknown product for the token is invalid.
    let r = a
        .call(
            "POST",
            "/v1/subscriptions/play/purchases",
            Some(&t),
            body(json!({"productId": "bp_premium_6m", "purchaseToken": token})),
        )
        .await;
    assert_eq!(r.code(), "INVALID_PURCHASE", "{:?}", r.body);
    // Pub/Sub push: a bad token is a 401, the good one expires the plan (type 13 = EXPIRED).
    f.play.set_subscription(
        &token,
        sub(
            &user,
            &token,
            StoreTransactionStatus::Expired,
            -Dur::days(1),
        ),
    );
    let data = base64::engine::general_purpose::STANDARD.encode(
        json!({"packageName": PKG, "subscriptionNotification": {"notificationType": 13, "purchaseToken": token}})
            .to_string(),
    );
    let msg = json!({"message": {"data": data, "messageId": format!("m-{token}")}});
    let (s, _) = raw(
        a,
        "/v1/webhooks/google-play",
        &[("authorization", "Bearer nope")],
        msg.clone(),
    )
    .await;
    assert_eq!(s, 401);
    let (s, _) = raw(a, "/v1/webhooks/google-play", &[], msg.clone()).await;
    assert_eq!(s, 401);
    for _ in 0..2 {
        let (s, b) = raw(
            a,
            "/v1/webhooks/google-play",
            &[("authorization", "Bearer push-ok")],
            msg.clone(),
        )
        .await;
        assert_eq!(s, 200, "{b:?}");
    }
    until("plan ended", || async { plan(a, &t).await == "FREE" }).await;
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM store_notifications WHERE notification_id = $1",
            &format!("m-{token}")
        )
        .await,
        1
    );
    // A malformed message is a 400.
    let (s, _) = raw(
        a,
        "/v1/webhooks/google-play",
        &[("authorization", "Bearer push-ok")],
        json!({"message": {"data": "!!!", "messageId": "bad"}}),
    )
    .await;
    assert!(s == 400 || s == 401, "{s}");
}

#[tokio::test]
async fn expiry_sweep_and_reconcile_follow_the_store() {
    let f = flow!();
    let a = &f.a;
    let (u1, t1) = member(a).await;
    let (u2, t2) = member(a).await;
    let (o1, o2) = (
        format!("o1-{}", oxb_kernel_core::ids::new_string()),
        format!("o2-{}", oxb_kernel_core::ids::new_string()),
    );
    for (u, o, t) in [(&u1, &o1, &t1), (&u2, &o2, &t2)] {
        f.apple.add_transaction(format!("tx-{o}"), app_tx(u, o));
        f.apple
            .set_subscription(sub(u, o, StoreTransactionStatus::Active, Dur::days(30)));
        let r = a
            .call(
                "POST",
                "/v1/subscriptions/app-store/purchases",
                Some(t),
                body(json!({"signedTransaction": format!("tx-{o}")})),
            )
            .await;
        assert_eq!(r.status, 200, "{:?}", r.body);
        assert_ne!(plan(a, t).await, "FREE");
    }
    // u1: the entitlement ran out, the store says it ended: the sweep expires it.
    sqlx::query(
        "UPDATE entitlements SET expires_at = now() - interval '1 minute' WHERE user_id = $1::uuid",
    )
    .bind(&u1)
    .execute(a.pool())
    .await
    .unwrap();
    f.apple.set_subscription(sub(
        &u1,
        &o1,
        StoreTransactionStatus::Expired,
        -Dur::minutes(1),
    ));
    run_job(a, "subscriptions.expiry-sweep", json!({})).await;
    until("u1 expired", || async { plan(a, &t1).await == "FREE" }).await;
    // u2: the store reports a refund the webhook missed: reconcile picks it up.
    let mut revoked = sub(&u2, &o2, StoreTransactionStatus::Revoked, Dur::days(30));
    revoked.revoked_at = Some(Utc::now());
    f.apple.set_subscription(revoked);
    run_job(a, "subscriptions.reconcile", json!({})).await;
    until("u2 revoked", || async { plan(a, &t2).await == "FREE" }).await;
}

#[tokio::test]
async fn safety_report_and_block_events_are_written_with_the_use_case() {
    let f = flow!();
    let a = &f.a;
    let (_me, t) = member(a).await;
    let (other, _) = member(a).await;
    let r = a
        .call(
            "POST",
            "/v1/safety/blocks",
            Some(&t),
            body(json!({"userId": other})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM outbox_events WHERE topic = 'safety.blocked' AND payload::text LIKE '%' || $1 || '%'",
            &other
        )
        .await,
        1
    );
    let (victim, _) = member(a).await;
    let r = a
        .call(
            "POST",
            "/v1/safety/reports",
            Some(&t),
            body(json!({"userId": victim, "reason": "SPAM_SCAM", "context": "PROFILE"})),
        )
        .await;
    assert!(r.status < 300, "{:?}", r.body);
    assert_eq!(
        count(
            a,
            "SELECT count(*) FROM outbox_events WHERE topic = 'safety.reported' AND payload::text LIKE '%' || $1 || '%'",
            &victim
        )
        .await,
        1
    );
}
