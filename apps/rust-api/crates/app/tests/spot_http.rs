//! HTTP checks of the spot operations on the booted app (memory drivers, a Postgres migrated by
//! `oxb_bin_cli migrate` through `TEST_DATABASE_URL`, skipped when unset). Order handling itself
//! is covered by `spot_flows.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;

use admin_common::*;
use chrono::{Duration, Utc};
use oxb_infra_security::{AUDIENCE_MEMBER, Claims};
use oxb_kernel_testkit::{email, seed_consent, seed_session, seed_user};
use serde_json::json;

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
    let one = format!("/v1/spot/orders/{}", oxb_kernel_core::ids::new_string());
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
