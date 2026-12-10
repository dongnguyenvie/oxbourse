//! OXB-15.37 (XAP-4, XAP-6, XAP-7, ENG-442): the check of a signed request and its order: key,
//! allow-list, `recvWindow`, timestamp, signature, replay, rate limits, scope.
//!
//! It needs `TEST_DATABASE_URL` and is skipped without it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod admin_common;
mod binary_common;

use std::sync::Arc;

use admin_common::{App, app_with};
use binary_common::member;
use oxb_infra_security::hmac_sha256_hex;
use oxb_kernel_core::codes;
use oxb_kernel_core::enums::ApiKeyScope;
use oxb_mod_apikeys::app::verify::RateLimits;
use oxb_mod_apikeys::app::{CreateApiKey, CreateApiKeyInput, UseCases};
use oxb_mod_apikeys_port::{KeyRequest, RateClass, SignedRequest};

fn cases(a: &App) -> UseCases {
    let deps = &a.rt.deps;
    UseCases::new(
        deps.db.clone(),
        deps.clock.clone(),
        deps.cipher.clone(),
        deps.cache.clone(),
        deps.ratelimit.clone(),
        deps.guards.clone(),
        Arc::new(oxb_app::adapters::ApikeysUsers::new(deps)),
    )
}

async fn key(c: &UseCases, member: &str, scope: ApiKeyScope, ips: &[&str]) -> CreateApiKey {
    c.create_api_key(CreateApiKeyInput {
        member_id: member.parse().unwrap(),
        label: "bot".to_owned(),
        scopes: vec![scope],
        ip_allowlist: ips.iter().map(|s| (*s).to_owned()).collect(),
    })
    .await
    .unwrap()
}

const IP: &str = "198.51.100.20";

/// A well signed request; `n` makes the payload, and so the signature, its own.
fn request(k: &CreateApiKey, n: u32, scope: ApiKeyScope) -> SignedRequest {
    let timestamp = chrono::Utc::now().timestamp_millis();
    let payload = format!("{timestamp}GET/v1/test/{n}");
    SignedRequest {
        api_key: k.key.api_key.clone(),
        timestamp,
        recv_window: None,
        signature: hmac_sha256_hex(k.secret_key.as_bytes(), payload.as_bytes()),
        payload,
        client_ip: IP.to_owned(),
        class: RateClass::Other,
        scope,
    }
}

async fn refusal(c: &UseCases, r: &SignedRequest) -> &'static str {
    c.verify_signed(r).await.unwrap_err().code()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_signed_request_is_checked_in_the_order_of_xap_7() {
    let Some(own) = oxb_kernel_testkit::isolated_db().await else {
        eprintln!("skipped: TEST_DATABASE_URL not set");
        return;
    };
    let a = app_with(&[
        ("DATABASE_URL", own.url()),
        (
            "APP_ENCRYPTION_KEY",
            "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
        ),
    ])
    .await
    .unwrap();
    let c = cases(&a);
    let (id, _) = member(&a).await;
    let reader = key(&c, &id, ApiKeyScope::Read, &[]).await;
    let pinned = key(&c, &id, ApiKeyScope::Read, &["203.0.113.1"]).await;
    let trader = key(&c, &id, ApiKeyScope::Trade, &[]).await;

    let who = c
        .verify_signed(&request(&reader, 1, ApiKeyScope::Read))
        .await
        .unwrap();
    assert_eq!(who.member_id.to_string(), id);
    assert_eq!(who.key_id, reader.key.id);
    // a trade key may read
    c.verify_signed(&request(&trader, 2, ApiKeyScope::Read))
        .await
        .unwrap();

    // each request is wrong in this step and every later one: the first failing step answers
    let mut r = request(&reader, 3, ApiKeyScope::Trade);
    r.api_key = "oxb0000".to_owned();
    r.recv_window = Some(0);
    r.signature = "00".to_owned();
    assert_eq!(refusal(&c, &r).await, codes::API_KEY_INVALID);

    let mut r = request(&pinned, 4, ApiKeyScope::Trade);
    r.recv_window = Some(0);
    r.signature = "00".to_owned();
    assert_eq!(refusal(&c, &r).await, codes::IP_NOT_ALLOWED);

    let mut r = request(&reader, 5, ApiKeyScope::Trade);
    r.recv_window = Some(60_001);
    r.timestamp -= 600_000;
    r.signature = "00".to_owned();
    assert_eq!(refusal(&c, &r).await, codes::BAD_REQUEST);

    for skew in [-6_000, 3_000] {
        let mut r = request(&reader, 6, ApiKeyScope::Trade);
        r.timestamp += skew;
        r.signature = "00".to_owned();
        assert_eq!(refusal(&c, &r).await, codes::TIMESTAMP_OUT_OF_WINDOW);
    }

    let mut r = request(&reader, 7, ApiKeyScope::Trade);
    r.signature = hmac_sha256_hex(b"another secret", r.payload.as_bytes());
    assert_eq!(refusal(&c, &r).await, codes::SIGNATURE_INVALID);

    // a signature is good once, whatever its case
    let mut r = request(&reader, 8, ApiKeyScope::Read);
    c.verify_signed(&r).await.unwrap();
    assert_eq!(refusal(&c, &r).await, codes::SIGNATURE_REPLAY);
    r.signature = r.signature.to_ascii_uppercase();
    r.scope = ApiKeyScope::Trade;
    assert_eq!(refusal(&c, &r).await, codes::SIGNATURE_REPLAY);

    assert_eq!(
        refusal(&c, &request(&reader, 9, ApiKeyScope::Trade)).await,
        codes::SCOPE_REQUIRED
    );

    // XAP-4: the limit is the member's, over every key, and comes before the scope
    let tight = cases(&a).with_rate_limits(RateLimits { order: 1, other: 1 });
    let mut first = request(&reader, 10, ApiKeyScope::Read);
    first.class = RateClass::Order;
    tight.verify_signed(&first).await.unwrap();
    let mut second = request(&trader, 11, ApiKeyScope::Read);
    second.class = RateClass::Order;
    assert_eq!(refusal(&tight, &second).await, codes::RATE_LIMITED);

    // the unsigned key check takes the same key, allow-list and scope steps (XAP-35)
    let unsigned = |k: &CreateApiKey, scope| KeyRequest {
        api_key: k.key.api_key.clone(),
        client_ip: IP.to_owned(),
        class: RateClass::Other,
        scope,
    };
    c.verify_key(&unsigned(&reader, ApiKeyScope::Read))
        .await
        .unwrap();
    for (k, scope, code) in [
        (&pinned, ApiKeyScope::Read, codes::IP_NOT_ALLOWED),
        (&reader, ApiKeyScope::Trade, codes::SCOPE_REQUIRED),
    ] {
        let err = c.verify_key(&unsigned(k, scope)).await.unwrap_err();
        assert_eq!(err.code(), code);
    }

    // a revoked key is unknown
    c.revoke_api_key(id.parse().unwrap(), reader.key.id)
        .await
        .unwrap();
    assert_eq!(
        refusal(&c, &request(&reader, 12, ApiKeyScope::Read)).await,
        codes::API_KEY_INVALID
    );
    a.pool().close().await;
    own.drop_database().await;
}
