//! OXB-15.16 (XAP-4): every native order operation counts a bearer session in the order class, and
//! the compat settings calls are counted in the other class. Needs a Postgres migrated by
//! `oxb_bin_cli migrate` (`TEST_DATABASE_URL`), skipped when unset.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;
mod binary_common;

use std::sync::{Arc, Mutex};

use admin_common::*;
use async_trait::async_trait;
use axum::body::Body;
use axum::http::Request;
use binary_common::member;
use futures_util::future::join_all;
use oxb_app::adapters::{FuturesAudit, FuturesBook, FuturesDepth, FuturesLedger, FuturesMatching};
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Module;
use oxb_mod_futures::app::{ApiPrincipal, EngineRisk, KeyRequest, LogFeeds, SignedRequest, Signer};
use oxb_mod_futures::{FuturesModule, Providers};
use oxb_mod_marketdata::MarketdataModule;
use serde_json::json;
use tower::ServiceExt;

/// More than twice the order burst (100 per 2 s window), so some are refused even when the calls
/// straddle two windows.
const FLOOD: usize = 220;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_native_order_operation_is_rate_limited() {
    let Some(a) = app().await else {
        eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
        return;
    };
    // The bodies do not matter: a call is counted when it arrives, before it is read.
    let operations = [
        ("placeFuturesOrder", "POST", "/v1/futures/orders"),
        ("cancelFuturesOrder", "DELETE", "/v1/futures/orders/1"),
        (
            "cancelAllFuturesOrders",
            "POST",
            "/v1/futures/orders/cancel-all",
        ),
        ("placeBinaryOrder", "POST", "/v1/binary/orders"),
        (
            "placeMyLeadPortfolioOrder",
            "POST",
            "/v1/copy/lead-portfolio/me/orders",
        ),
        (
            "cancelMyLeadPortfolioOrder",
            "DELETE",
            "/v1/copy/lead-portfolio/me/orders/1",
        ),
        (
            "cancelAllMyLeadPortfolioOrders",
            "DELETE",
            "/v1/copy/lead-portfolio/me/orders",
        ),
        (
            "closeMyLeadPortfolioPosition",
            "POST",
            "/v1/copy/lead-portfolio/me/positions/BTCUSDTPERP/close",
        ),
    ];
    let mut unlimited = Vec::new();
    for (operation, method, path) in operations {
        // a member of its own; `App::call` sends every request from another IP
        let (_, token) = member(&a).await;
        let answers =
            join_all((0..FLOOD).map(|_| a.call(method, path, Some(&token), Some(json!({}))))).await;
        match answers.iter().find(|r| r.status == 429) {
            Some(r) => {
                assert_eq!(r.code(), "RATE_LIMITED", "{operation}: {:?}", r.body);
                assert!(r.retry_after.is_some(), "{operation}: no Retry-After");
            }
            None => unlimited.push(operation),
        }
    }
    assert!(unlimited.is_empty(), "never answered 429: {unlimited:?}");
}

/// Records the class a compat call is counted in, then refuses it: the handler goes no further.
#[derive(Default)]
struct ClassSpy(Mutex<Vec<String>>);

#[async_trait]
impl Signer for ClassSpy {
    async fn verify(&self, req: &SignedRequest) -> Result<ApiPrincipal, AppError> {
        self.0.lock().unwrap().push(format!("{:?}", req.class));
        Err(AppError::unauthenticated("spy"))
    }

    async fn verify_key(&self, _: &KeyRequest) -> Result<ApiPrincipal, AppError> {
        Err(AppError::unauthenticated("spy"))
    }
}

#[tokio::test]
async fn only_compat_place_and_cancel_are_in_the_order_class() {
    let Some(a) = app().await else {
        eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
        return;
    };
    let deps = &a.rt.deps;
    let spy = Arc::new(ClassSpy::default());
    let futures = FuturesModule::new(
        deps,
        Providers {
            funds: Arc::new(FuturesLedger::new(deps)),
            matching: Arc::new(FuturesMatching::new(deps)),
            risk: Arc::new(EngineRisk),
            feeds: Arc::new(LogFeeds::new(&deps.eventlog)),
            audit: Arc::new(FuturesAudit::new(deps)),
            book: Arc::new(FuturesBook::new(deps)),
            signer: spy.clone(),
            depth: Arc::new(FuturesDepth::new(MarketdataModule::new(deps).depth())),
        },
    );
    let router = futures.extra_router().unwrap();
    for (method, path, class) in [
        ("POST", "/fapi/v1/order", "Order"),
        ("DELETE", "/fapi/v1/order", "Order"),
        ("POST", "/fapi/v1/leverage", "Other"),
        ("POST", "/fapi/v1/marginType", "Other"),
        ("POST", "/fapi/v1/positionSide/dual", "Other"),
    ] {
        let req = Request::builder()
            .method(method)
            .uri(path)
            .header("x-oxb-apikey", "oxbspy")
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from("timestamp=1&signature=spy"))
            .unwrap();
        router.clone().oneshot(req).await.unwrap();
        let seen = spy.0.lock().unwrap().pop();
        assert_eq!(seen.as_deref(), Some(class), "{method} {path}");
    }
}
