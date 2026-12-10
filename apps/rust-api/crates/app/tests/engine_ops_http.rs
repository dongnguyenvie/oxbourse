//! OXB-15.37 (ENG-441, ENG-444): the order operations past their refusals, through the real router
//! with a matching shard and the projectors running on the memory event log: spot and futures
//! place, cancel and cancel-all, `listSpotMyTrades`, `adjustFuturesMargin`,
//! `listFuturesFundingRates` (RSK-32), and the compat surfaces `/api/v3` and `/fapi/v1` with the
//! futures user data stream (XAP-30, XAP-31, XAP-36). The spot compat surface also has the ccxt
//! suite of `packages/compat-contract` (XAP-32).
//!
//! It needs `TEST_DATABASE_URL`; each test runs on a database of its own and is skipped without it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod admin_common;
mod binary_common;

use std::sync::Arc;
use std::time::Duration;

use admin_common::{App, Resp, app_with_background};
use axum::body::Body;
use axum::http::{Request, header};
use binary_common::member;
use futures_util::StreamExt;
use oxb_app::adapters::LedgerAdmin;
use oxb_infra_security::hmac_sha256_hex;
use oxb_kernel_core::enums::ApiKeyScope;
use oxb_kernel_testkit::IsolatedDb;
use oxb_mod_apikeys::app::{CreateApiKey, CreateApiKeyInput, UseCases as ApiKeys};
use oxb_mod_binary::ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewPosting, Owner, Side, SubBalance, Uuid,
    WalletType,
};
use oxb_mod_futures::app::mark_feed::{MarkLog, MarkTick};
use oxb_mod_ledger::LedgerModule;
use oxb_mod_spot::app::matching_service::{MemorySnapshotStore, ShardSettings, run_shard};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;

const ETH: &str = "0192a000-0000-7000-8000-000000000001";
const USDC: &str = "0192a000-0000-7000-8000-000000000003";
const PERP: &str = "BTCUSDTPERP";
const SPOT: &str = "ETHUSDC";

/// The app with its engines: a spot and a perp shard and the spot and futures projectors. The
/// memory event log is one per process, so every test takes a shard number of its own.
struct Exchange {
    a: App,
    own: IsolatedDb,
    tasks: Vec<tokio::task::JoinHandle<()>>,
}

impl Exchange {
    async fn start(shard: u32) -> Option<Self> {
        let own = oxb_kernel_testkit::isolated_db().await?;
        let url = own.url().to_owned();
        let shards = format!("{SPOT}={shard},{PERP}={shard}");
        let pairs = [
            ("DATABASE_URL", url.as_str()),
            ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
            ("AUTH_EMAIL_CODE_ENABLED", "true"),
            ("SMTP_HOST", ""),
            (
                "APP_ENCRYPTION_KEY",
                "MDEyMzQ1Njc4OTAxMjM0NTY3ODkwMTIzNDU2Nzg5MDE=",
            ),
            ("ENGINE_SHARDS", shards.as_str()),
        ];
        let (a, mut tasks) = app_with_background(&pairs, &["spot", "futures"]).await?;
        for settings in [ShardSettings::spot(shard), ShardSettings::perp(shard)] {
            let log = a.rt.deps.eventlog.clone();
            tasks.push(tokio::spawn(async move {
                let _ = run_shard(
                    log,
                    Arc::new(MemorySnapshotStore::default()),
                    settings,
                    std::future::pending(),
                )
                .await;
            }));
        }
        Some(Self { a, own, tasks })
    }

    async fn stop(self) {
        for t in &self.tasks {
            t.abort();
        }
        self.a.pool().close().await;
        self.own.drop_database().await;
    }
}

macro_rules! exchange {
    ($shard:expr) => {
        match Exchange::start($shard).await {
            Some(x) => x,
            None => {
                eprintln!("skipped: TEST_DATABASE_URL not set");
                return;
            }
        }
    };
}

/// A request with explicit headers.
async fn send(
    a: &App,
    method: &str,
    uri: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> Resp {
    let mut req = Request::builder()
        .method(method)
        .uri(uri)
        .header("x-forwarded-for", "198.51.100.11");
    for (k, v) in headers {
        req = req.header(*k, *v);
    }
    let req = match body {
        Some(b) => req
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string())),
        None => req.body(Body::empty()),
    }
    .unwrap();
    let resp = a.router.clone().oneshot(req).await.unwrap();
    let status = resp.status().as_u16();
    let content_type = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_owned();
    let bytes = axum::body::to_bytes(resp.into_body(), 1 << 22)
        .await
        .unwrap();
    Resp {
        status,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        content_type,
        retry_after: None,
    }
}

/// A member's `POST` with a fresh or given `Idempotency-Key`.
async fn post(a: &App, token: &str, path: &str, key: &str, body: Value) -> Resp {
    let bearer = format!("Bearer {token}");
    send(
        a,
        "POST",
        path,
        &[("authorization", &bearer), ("idempotency-key", key)],
        Some(body),
    )
    .await
}

fn assert_problem(r: &Resp, status: u16, code: &str, what: &str) {
    assert_eq!((r.status, r.code()), (status, code), "{what}: {:?}", r.body);
    assert!(
        r.content_type.starts_with("application/problem+json"),
        "{what}: {}",
        r.content_type
    );
}

/// The id of a placed order: 200, or 202 when the engine had not answered within 1 s (XAP-5).
fn order_id(r: &Resp) -> String {
    assert!(matches!(r.status, 200 | 202), "{:?}", r.body);
    r.body["order"]["orderId"].as_str().unwrap().to_owned()
}

fn order_status(r: &Resp) -> String {
    r.body["order"]["status"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_uppercase()
}

fn sorted(v: &Value) -> Vec<String> {
    let mut ids: Vec<String> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_str().unwrap().to_owned())
        .collect();
    ids.sort();
    ids
}

/// Credits `amount` of `asset` to the member's real `wallet`.
async fn fund(a: &App, member: &str, asset: Uuid, wallet: WalletType, amount: i128) {
    let deps = &a.rt.deps;
    let ledger = LedgerModule::new(deps, Arc::new(LedgerAdmin::new(deps))).ledger();
    let key = |owner| AccountKey {
        owner,
        asset_id: asset,
        book: Book::Real,
        wallet_type: wallet,
        sub_balance: SubBalance::Available,
    };
    let mut tx = deps.db.begin().await.unwrap();
    let from = ledger
        .account(&mut tx, &key(Owner::System("test_funding".into())))
        .await
        .unwrap();
    let to = ledger
        .account(&mut tx, &key(Owner::Member(member.parse().unwrap())))
        .await
        .unwrap();
    let posting = |account_id, side| NewPosting {
        account_id,
        side,
        amount: Amount::from_minor(amount),
    };
    ledger
        .post(
            &mut tx,
            &NewEntry {
                idempotency_key: format!("test:fund:{}", Uuid::now_v7()),
                kind: EntryKind::Deposit,
                reference: None,
                reverses_entry_id: None,
                postings: vec![posting(from, Side::Debit), posting(to, Side::Credit)],
            },
        )
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

/// Polls `path` as the member until `ready`; the last answer.
async fn until(a: &App, token: &str, path: &str, ready: impl Fn(&Value) -> bool) -> Value {
    let mut last = Value::Null;
    for _ in 0..100 {
        last = a.call("GET", path, Some(token), None).await.body;
        if ready(&last) {
            return last;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("{path} never got there: {last}");
}

fn rows(v: &Value) -> usize {
    v["data"].as_array().map_or(0, Vec::len)
}

/// A `READ`+`TRADE` API key of `member`.
async fn api_key(a: &App, member: &str) -> CreateApiKey {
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
        label: "compat".to_owned(),
        scopes: vec![ApiKeyScope::Read, ApiKeyScope::Trade],
        ip_allowlist: Vec::new(),
    })
    .await
    .unwrap()
}

/// A signed compat call: the parameters, `timestamp` and the signature in the query.
async fn signed(a: &App, key: &CreateApiKey, method: &str, path: &str, query: &str) -> Resp {
    // each request its own timestamp, so no signature repeats (a repeat is a replay)
    tokio::time::sleep(Duration::from_millis(60)).await;
    let at = chrono::Utc::now().timestamp_millis();
    let query = if query.is_empty() {
        format!("timestamp={at}")
    } else {
        format!("{query}&timestamp={at}")
    };
    let signature = hmac_sha256_hex(key.secret_key.as_bytes(), query.as_bytes());
    send(
        a,
        method,
        &format!("{path}?{query}&signature={signature}"),
        &[("X-OXB-APIKEY", key.key.api_key.as_str())],
        None,
    )
    .await
}

fn ok(r: Resp) -> Value {
    assert_eq!(r.status, 200, "{:?}", r.body);
    r.body
}

/// A compat refusal: `{ code, msg }` (XAP-33).
fn assert_compat(r: &Resp, code: i64, what: &str) {
    assert!(r.status >= 400, "{what}: {:?}", r.body);
    assert_eq!(r.body["code"].as_i64(), Some(code), "{what}: {:?}", r.body);
}

fn spot_order(side: &str, price: &str, quantity: &str) -> Value {
    json!({ "symbol": SPOT, "side": side, "type": "LIMIT", "price": price, "quantity": quantity })
}

/// Creates `ETHUSDC` and two members: a seller with ETH and a buyer with USDC.
async fn spot_market(a: &App) -> ((String, String), (String, String)) {
    let admin = a.staff("admin").await;
    let market = json!({
        "symbol": SPOT, "baseAssetId": ETH, "quoteAssetId": USDC,
        "tickSize": "0.01", "stepSize": "0.0001", "minNotional": "5"
    });
    let r = a
        .call(
            "POST",
            "/v1/admin/spot/markets",
            Some(&admin.token),
            Some(market),
        )
        .await;
    assert_eq!(r.status, 201, "{:?}", r.body);
    let (seller, buyer) = (member(a).await, member(a).await);
    let eth = ETH.parse().unwrap();
    fund(
        a,
        &seller.0,
        eth,
        WalletType::Spot,
        10_000_000_000_000_000_000,
    )
    .await;
    fund(
        a,
        &buyer.0,
        USDC.parse().unwrap(),
        WalletType::Spot,
        10_000_000_000,
    )
    .await;
    (seller, buyer)
}

/// SPT-7, SPT-8, SPT-9: `cancelSpotOrder`, `cancelAllSpotOrders` and `listSpotMyTrades`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn spot_orders_are_cancelled_and_their_trades_listed() {
    let x = exchange!(1);
    let a = &x.a;
    let ((_, seller), (_, buyer)) = spot_market(a).await;
    let place = async |token: &str, body: Value| {
        order_id(
            &post(
                a,
                token,
                "/v1/spot/orders",
                &Uuid::now_v7().to_string(),
                body,
            )
            .await,
        )
    };
    let cancel = async |token: &str, id: &str| {
        a.call(
            "DELETE",
            &format!("/v1/spot/orders/{id}"),
            Some(token),
            None,
        )
        .await
    };

    // two fills of the seller's resting order
    let ask = place(&seller, spot_order("SELL", "100", "1")).await;
    let first = place(&buyer, spot_order("BUY", "100", "0.2")).await;
    let second = place(&buyer, spot_order("BUY", "100", "0.3")).await;

    // my trades: newest first, each from the member's side, paged
    let path = format!("/v1/spot/my-trades?symbol={SPOT}");
    let mine = until(a, &buyer, &path, |v| rows(v) == 2).await;
    assert_eq!(mine["data"][0]["orderId"], second.as_str(), "{mine}");
    assert_eq!(mine["data"][1]["orderId"], first.as_str(), "{mine}");
    let theirs = until(a, &seller, &path, |v| rows(v) == 2).await;
    assert_eq!(theirs["data"][0]["orderId"], ask.as_str(), "{theirs}");
    let page = a
        .call("GET", &format!("{path}&first=1"), Some(&buyer), None)
        .await;
    assert_eq!(page.body["pageInfo"]["hasNextPage"], true);
    let cursor = page.body["pageInfo"]["endCursor"].as_str().unwrap();
    let next = a
        .call(
            "GET",
            &format!("{path}&first=1&after={cursor}"),
            Some(&buyer),
            None,
        )
        .await;
    assert_eq!(next.body["data"][0]["orderId"], first.as_str());
    let r = a
        .call("GET", "/v1/spot/my-trades?after=zz", Some(&buyer), None)
        .await;
    assert!(matches!(r.status, 400 | 422), "bad cursor: {:?}", r.body);
    let (_, stranger) = member(a).await;
    let r = a.call("GET", &path, Some(&stranger), None).await;
    assert_eq!(rows(&r.body), 0);

    // cancel: not another member's, once, and not a filled order
    let r = cancel(&buyer, &ask).await;
    assert_problem(&r, 409, "ORDER_NOT_OPEN", "another member's order");
    let r = cancel(&seller, &ask).await;
    assert_eq!(r.status, 200, "cancelSpotOrder: {:?}", r.body);
    assert_eq!(order_status(&r), "CANCELED");
    until(a, &seller, "/v1/spot/open-orders", |v| rows(v) == 0).await;
    let r = cancel(&seller, &ask).await;
    assert_problem(&r, 409, "ORDER_NOT_OPEN", "cancelled twice");
    let r = cancel(&buyer, &first).await;
    assert_problem(&r, 409, "ORDER_NOT_OPEN", "a filled order");
    let r = cancel(&buyer, "x").await;
    assert_problem(&r, 422, "VALIDATION_FAILED", "a bad id");

    // cancel-all: every resting order of the member, nobody else's; a halted market takes it
    let one = place(&seller, spot_order("SELL", "101", "0.1")).await;
    let two = place(&seller, spot_order("SELL", "102", "0.1")).await;
    let bid = place(&buyer, spot_order("BUY", "99", "0.1")).await;
    until(a, &seller, "/v1/spot/open-orders", |v| rows(v) == 2).await;
    let admin = a.staff("admin").await;
    let r = a
        .call(
            "POST",
            &format!("/v1/admin/spot/markets/{SPOT}/halt"),
            Some(&admin.token),
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let all = async |token: &str, body: Value| {
        a.call(
            "POST",
            "/v1/spot/orders/cancel-all",
            Some(token),
            Some(body),
        )
        .await
    };
    let r = all(&seller, json!({ "symbol": SPOT })).await;
    assert_eq!(r.status, 200, "cancelAllSpotOrders: {:?}", r.body);
    let mut want = vec![one, two];
    want.sort();
    assert_eq!(sorted(&r.body["canceledOrderIds"]), want);
    until(a, &seller, "/v1/spot/open-orders", |v| rows(v) == 0).await;
    let r = all(&seller, json!({ "symbol": SPOT })).await;
    assert_eq!(r.body["canceledOrderIds"], json!([]), "nothing left");
    // without a symbol: every market where the member has open orders
    let r = all(&buyer, json!({})).await;
    assert_eq!(sorted(&r.body["canceledOrderIds"]), [bid]);
    let r = all(&buyer, json!({ "symbol": "NOSUCH" })).await;
    assert_problem(&r, 404, "UNKNOWN_SYMBOL", "cancel-all unknown market");
    x.stop().await;
}

/// XAP-30, XAP-33: the signed endpoints of `/api/v3`.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_spot_compat_signed_endpoints_answer_their_shapes() {
    let x = exchange!(2);
    let a = &x.a;
    let ((seller_id, _), (buyer_id, _)) = spot_market(a).await;
    let seller = api_key(a, &seller_id).await;
    let buyer = api_key(a, &buyer_id).await;
    let order = "/api/v3/order";
    let limit = |side: &str, quantity: &str, extra: &str| {
        format!("symbol={SPOT}&side={side}&type=LIMIT&price=100&quantity={quantity}{extra}")
    };

    let placed = ok(signed(
        a,
        &seller,
        "POST",
        order,
        &limit("SELL", "1", "&newClientOrderId=ask-1"),
    )
    .await);
    assert_eq!(placed["symbol"], SPOT);
    assert_eq!(placed["status"], "NEW", "{placed}");
    assert_eq!(placed["type"], "LIMIT");
    assert_eq!(placed["side"], "SELL");
    assert_eq!(placed["price"], "100.00000000");
    assert_eq!(placed["origQty"], "1.00000000");
    assert_eq!(placed["clientOrderId"], "ask-1");
    assert!(placed["transactTime"].is_i64() && placed["fills"].is_array());
    let id = placed["orderId"].as_i64().unwrap();

    let by_id = ok(signed(
        a,
        &seller,
        "GET",
        order,
        &format!("symbol={SPOT}&orderId={id}"),
    )
    .await);
    assert_eq!(by_id["orderId"], id);
    let by_client = ok(signed(
        a,
        &seller,
        "GET",
        order,
        &format!("symbol={SPOT}&origClientOrderId=ask-1"),
    )
    .await);
    assert_eq!(by_client["orderId"], id);
    let open = ok(signed(a, &seller, "GET", "/api/v3/openOrders", "").await);
    assert_eq!(open.as_array().unwrap().len(), 1, "{open}");

    ok(signed(a, &buyer, "POST", order, &limit("BUY", "0.2", "")).await);
    let mut trades = Value::Null;
    for _ in 0..50 {
        trades = ok(signed(
            a,
            &buyer,
            "GET",
            "/api/v3/myTrades",
            &format!("symbol={SPOT}"),
        )
        .await);
        if trades.as_array().is_some_and(|t| !t.is_empty()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(trades[0]["qty"], "0.20000000", "{trades}");
    assert_eq!(trades[0]["isBuyer"], true);
    assert_eq!(trades[0]["isMaker"], false);
    assert_eq!(trades[0]["commissionAsset"], "ETH", "{trades}");

    let account = ok(signed(a, &buyer, "GET", "/api/v3/account", "").await);
    assert_eq!(account["accountType"], "SPOT");
    assert!(
        account["balances"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["asset"] == "USDC" && b["free"] == "9980.00000000"),
        "{account}"
    );

    let gone = ok(signed(
        a,
        &seller,
        "DELETE",
        order,
        &format!("symbol={SPOT}&orderId={id}"),
    )
    .await);
    assert_eq!(gone["status"], "CANCELED", "{gone}");
    assert_eq!(gone["origClientOrderId"], "ask-1");
    let history = ok(signed(
        a,
        &seller,
        "GET",
        "/api/v3/allOrders",
        &format!("symbol={SPOT}"),
    )
    .await);
    assert_eq!(history[0]["orderId"], id, "{history}");
    assert_eq!(history[0]["executedQty"], "0.20000000");

    for (method, path, query, code) in [
        (
            "POST",
            order,
            format!("symbol={SPOT}&side=BUY&type=LIMIT&quantity=1"),
            -1102,
        ),
        (
            "POST",
            order,
            format!("symbol={SPOT}&side=BUY&type=STOP&quantity=1"),
            -1116,
        ),
        (
            "POST",
            order,
            format!("symbol={SPOT}&side=UP&type=MARKET&quantity=1"),
            -1100,
        ),
        ("GET", order, format!("symbol={SPOT}&orderId=999999"), -2013),
        (
            "DELETE",
            order,
            format!("symbol={SPOT}&orderId=999999"),
            -2011,
        ),
        ("GET", order, format!("symbol={SPOT}"), -1102),
    ] {
        let r = signed(a, &seller, method, path, &query).await;
        assert_compat(&r, code, &query);
    }
    x.stop().await;
}

/// The mark price of the perp as the risk service publishes it.
async fn mark(a: &App, price: u64) {
    let tick: String =
        sqlx::query_scalar("SELECT tick_size::text FROM futures_markets WHERE symbol = $1")
            .bind(PERP)
            .fetch_one(a.pool())
            .await
            .unwrap();
    let tick: f64 = tick.parse().unwrap();
    let ticks = (price as f64 / tick).round() as u64;
    let at_ms = chrono::Utc::now().timestamp_millis();
    MarkLog::new(a.rt.deps.eventlog.clone())
        .append(&MarkTick {
            id: format!("mark.{PERP}.{at_ms}"),
            symbol: PERP.to_owned(),
            at_ms,
            mark_price: ticks,
            index_price: ticks,
            basis: 0,
            basis_ema: 0,
            source: "none".to_owned(),
            index_id: format!("index.{PERP}.{at_ms}"),
            degraded: false,
        })
        .await
        .unwrap();
}

/// A member with 10 000 of the perp's settle asset in the futures wallet: (id, token).
async fn trader(a: &App) -> (String, String) {
    let m = member(a).await;
    let settle: String =
        sqlx::query_scalar("SELECT settle_asset_id::text FROM futures_markets WHERE symbol = $1")
            .bind(PERP)
            .fetch_one(a.pool())
            .await
            .unwrap();
    fund(
        a,
        &m.0,
        settle.parse().unwrap(),
        WalletType::Futures,
        10_000_000_000,
    )
    .await;
    m
}

fn perp_order(side: &str, price: &str, quantity: &str) -> Value {
    json!({ "symbol": PERP, "side": side, "type": "LIMIT", "price": price, "quantity": quantity })
}

/// FUT-4, FUT-11, FUT-12, FUT-18, SPT-8, RSK-10, RSK-11: place, cancel, cancel-all and margin.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn futures_orders_are_placed_cancelled_and_their_margin_adjusted() {
    let x = exchange!(3);
    let a = &x.a;
    mark(a, 60_000).await;
    let (_, long) = trader(a).await;
    let (_, short) = trader(a).await;
    let (_, poor) = member(a).await;
    let path = "/v1/futures/orders";
    let place = async |token: &str, body: Value| {
        post(a, token, path, &Uuid::now_v7().to_string(), body).await
    };

    // placeFuturesOrder: the order rests; the key makes a repeat the same order
    let first = post(a, &long, path, "k1", perp_order("BUY", "59000", "0.01")).await;
    let resting = order_id(&first);
    until(a, &long, &format!("{path}/{resting}"), |v| {
        v["order"]["status"] == "NEW"
    })
    .await;
    let again = post(a, &long, path, "k1", perp_order("BUY", "59000", "0.01")).await;
    assert_eq!(order_id(&again), resting);
    let r = post(a, &long, path, "k1", perp_order("BUY", "59000", "0.02")).await;
    assert_problem(&r, 409, "IDEMPOTENCY_CONFLICT", "key reused");
    let r = a
        .call(
            "POST",
            path,
            Some(&long),
            Some(perp_order("BUY", "59000", "0.01")),
        )
        .await;
    assert_problem(&r, 422, "VALIDATION_FAILED", "no Idempotency-Key");
    for (body, status, code) in [
        (
            perp_order("BUY", "59000.000001", "0.01"),
            400,
            "INVALID_TICK",
        ),
        (perp_order("BUY", "59000", "0.0000001"), 400, "INVALID_LOT"),
        (perp_order("BUY", "-1", "0.01"), 422, "VALIDATION_FAILED"),
        (
            json!({ "symbol": "NOSUCHPERP", "side": "BUY", "type": "LIMIT", "price": "1", "quantity": "1" }),
            404,
            "UNKNOWN_SYMBOL",
        ),
    ] {
        let r = place(&long, body.clone()).await;
        assert_problem(&r, status, code, &body.to_string());
    }
    let r = place(&poor, perp_order("BUY", "59000", "0.01")).await;
    assert_problem(&r, 400, "INSUFFICIENT_MARGIN", "no balance");

    // cancelFuturesOrder: not another member's, and once
    let cancel = async |token: &str, id: &str| {
        a.call("DELETE", &format!("{path}/{id}"), Some(token), None)
            .await
    };
    let r = cancel(&short, &resting).await;
    assert_problem(&r, 409, "ORDER_NOT_OPEN", "another member's order");
    let r = cancel(&long, &resting).await;
    assert_eq!(r.status, 200, "cancelFuturesOrder: {:?}", r.body);
    assert_eq!(order_status(&r), "CANCELED");
    until(a, &long, "/v1/futures/open-orders", |v| rows(v) == 0).await;
    let r = cancel(&long, &resting).await;
    assert_problem(&r, 409, "ORDER_NOT_OPEN", "cancelled twice");
    let r = cancel(&long, "x").await;
    assert_problem(&r, 422, "VALIDATION_FAILED", "a bad id");

    // cancelAllFuturesOrders: the resting and the untriggered ones of the member only
    let all = async |token: &str, body: Value| {
        a.call(
            "POST",
            "/v1/futures/orders/cancel-all",
            Some(token),
            Some(body),
        )
        .await
    };
    let one = order_id(&place(&long, perp_order("BUY", "59000", "0.01")).await);
    let two = order_id(&place(&long, perp_order("BUY", "58000", "0.01")).await);
    let stop = order_id(
        &place(
            &long,
            json!({ "symbol": PERP, "side": "BUY", "type": "STOP_MARKET", "stopPrice": "65000", "quantity": "0.01" }),
        )
        .await,
    );
    let other = order_id(&place(&short, perp_order("SELL", "62000", "0.01")).await);
    until(a, &long, "/v1/futures/open-orders", |v| rows(v) == 3).await;
    let r = all(&long, json!({ "symbol": "NOSUCHPERP" })).await;
    assert_problem(&r, 404, "UNKNOWN_SYMBOL", "cancel-all unknown market");
    let r = all(&long, json!({ "symbol": PERP })).await;
    assert_eq!(r.status, 200, "cancelAllFuturesOrders: {:?}", r.body);
    let mut want = vec![one, two, stop];
    want.sort();
    assert_eq!(sorted(&r.body["canceledOrderIds"]), want);
    until(a, &long, "/v1/futures/open-orders", |v| rows(v) == 0).await;
    let r = all(&long, json!({})).await;
    assert_eq!(r.body["canceledOrderIds"], json!([]), "nothing left");
    let r = all(&short, json!({})).await;
    assert_eq!(sorted(&r.body["canceledOrderIds"]), [other]);

    // adjustFuturesMargin: an isolated position, added to and removed from
    let margin = format!("/v1/futures/positions/{PERP}/margin");
    let add = json!({ "type": "ADD", "amount": "10" });
    let r = a
        .call(
            "POST",
            "/v1/futures/margin-type",
            Some(&long),
            Some(json!({ "symbol": PERP, "marginType": "ISOLATED" })),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let r = post(a, &long, &margin, "m0", add.clone()).await;
    assert_problem(&r, 409, "NO_POSITION", "no position yet");
    order_id(&place(&short, perp_order("SELL", "60000", "0.01")).await);
    order_id(&place(&long, perp_order("BUY", "60000", "0.01")).await);
    let held = until(a, &long, "/v1/futures/positions", |v| {
        v["positions"].as_array().is_some_and(|p| !p.is_empty())
    })
    .await;
    let margin_of = |v: &Value| v["margin"].as_str().unwrap().parse::<f64>().unwrap();
    let before = margin_of(&held["positions"][0]);
    let r = post(a, &long, &margin, "m1", add.clone()).await;
    assert_eq!(r.status, 200, "adjustFuturesMargin: {:?}", r.body);
    assert!((margin_of(&r.body["position"]) - before - 10.0).abs() < 1e-6);
    let r = post(a, &long, &margin, "m1", add).await;
    assert!(
        (margin_of(&r.body["position"]) - before - 10.0).abs() < 1e-6,
        "a repeat adds nothing: {:?}",
        r.body
    );
    let r = post(
        a,
        &long,
        &margin,
        "m1",
        json!({ "type": "ADD", "amount": "11" }),
    )
    .await;
    assert_problem(&r, 409, "IDEMPOTENCY_CONFLICT", "key reused");
    let r = post(
        a,
        &long,
        &margin,
        "m2",
        json!({ "type": "REMOVE", "amount": "100000" }),
    )
    .await;
    assert_problem(&r, 400, "INSUFFICIENT_MARGIN", "remove too much");
    let r = post(
        a,
        &long,
        &margin,
        "m3",
        json!({ "type": "REMOVE", "amount": "10" }),
    )
    .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert!((margin_of(&r.body["position"]) - before).abs() < 1e-6);
    let r = post(
        a,
        &long,
        &margin,
        "m4",
        json!({ "type": "ADD", "amount": "0" }),
    )
    .await;
    assert_problem(&r, 422, "VALIDATION_FAILED", "zero");
    x.stop().await;
}

/// XAP-30, XAP-36, RSK-32: the public endpoints of `/fapi/v1` and the funding history.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_futures_compat_public_endpoints_answer_their_shapes() {
    let x = exchange!(4);
    let a = &x.a;
    mark(a, 60_000).await;
    let (_, token) = trader(a).await;
    order_id(
        &post(
            a,
            &token,
            "/v1/futures/orders",
            "d1",
            perp_order("BUY", "59000", "0.01"),
        )
        .await,
    );
    let get = async |path: &str| send(a, "GET", path, &[], None).await;

    assert_eq!(ok(get("/fapi/v1/ping").await), json!({}));
    assert!(ok(get("/fapi/v1/time").await)["serverTime"].is_i64());
    let info = ok(get("/fapi/v1/exchangeInfo").await);
    let entry = info["symbols"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["symbol"] == PERP)
        .unwrap_or_else(|| panic!("{info}"));
    assert_eq!(entry["contractType"], "PERPETUAL");
    assert_eq!(entry["status"], "TRADING");
    let filters: Vec<&str> = entry["filters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["filterType"].as_str().unwrap())
        .collect();
    for f in ["PRICE_FILTER", "LOT_SIZE", "MIN_NOTIONAL"] {
        assert!(filters.contains(&f), "{filters:?}");
    }
    let mut depth = Value::Null;
    for _ in 0..50 {
        depth = ok(get(&format!("/fapi/v1/depth?symbol={PERP}")).await);
        if depth["bids"].as_array().is_some_and(|b| !b.is_empty()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(
        depth["bids"][0],
        json!(["59000.00000000", "0.01000000"]),
        "{depth}"
    );
    assert_eq!(depth["asks"], json!([]));
    assert_eq!(
        ok(get(&format!("/fapi/v1/klines?symbol={PERP}&interval=1m")).await),
        json!([]),
        "no trade yet"
    );
    let premium = ok(get(&format!("/fapi/v1/premiumIndex?symbol={PERP}")).await);
    assert_eq!(premium["markPrice"], "60000.00000000", "{premium}");
    assert!(premium["nextFundingTime"].is_i64());
    assert!(ok(get("/fapi/v1/premiumIndex").await).is_array());

    // RSK-32: the native history is newest first with the next time on the 8 h grid
    const EIGHT_HOURS: i64 = 8 * 60 * 60 * 1000;
    let funding = format!("/v1/futures/funding-rates?symbol={PERP}");
    let empty = ok(get(&funding).await);
    assert_eq!(empty["rates"], json!([]), "{empty}");
    let next = empty["nextFundingTime"]
        .as_i64()
        .or_else(|| empty["nextFundingTime"].as_str()?.parse().ok());
    if let Some(next) = next {
        assert_eq!(next % EIGHT_HOURS, 0);
        assert!(next > chrono::Utc::now().timestamp_millis());
    } else {
        assert!(empty["nextFundingTime"].is_string(), "{empty}");
    }
    assert_eq!(
        ok(get(&format!("/fapi/v1/fundingRate?symbol={PERP}")).await),
        json!([])
    );

    for (path, code) in [
        ("/fapi/v1/depth", -1102),
        ("/fapi/v1/depth?symbol=NOSUCHPERP", -1121),
        ("/fapi/v1/klines?symbol=BTCUSDTPERP&interval=7m", -1100),
        ("/fapi/v1/depth?symbol=BTCUSDTPERP&limit=0", -1100),
        ("/fapi/v1/premiumIndex?symbol=NOSUCHPERP", -1121),
    ] {
        assert_compat(&get(path).await, code, path);
    }
    x.stop().await;
}

/// XAP-30, XAP-31, XAP-36, XAP-37: the signed endpoints of `/fapi/v1`, the listen key and the
/// user data stream.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_futures_compat_signed_endpoints_and_user_stream() {
    let x = exchange!(5);
    let a = &x.a;
    mark(a, 60_000).await;
    let (long_id, _) = trader(a).await;
    let (short_id, _) = trader(a).await;
    let long = api_key(a, &long_id).await;
    let short = api_key(a, &short_id).await;
    let header = [("X-OXB-APIKEY", long.key.api_key.as_str())];
    let theirs = [("X-OXB-APIKEY", short.key.api_key.as_str())];

    // the listen key: one live key per member, kept alive and closed by its owner only
    let key_path = "/fapi/v1/listenKey";
    let listen = ok(send(a, "POST", key_path, &header, None).await)["listenKey"]
        .as_str()
        .unwrap()
        .to_owned();
    let again = ok(send(a, "POST", key_path, &header, None).await);
    assert_eq!(again["listenKey"], listen.as_str());
    let with_key = format!("{key_path}?listenKey={listen}");
    ok(send(a, "PUT", &with_key, &header, None).await);
    assert_compat(
        &send(a, "PUT", &with_key, &theirs, None).await,
        -1125,
        "another member's key",
    );
    assert_compat(
        &send(a, "POST", key_path, &[], None).await,
        -2014,
        "no API key",
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let router = a.router.clone();
    let server = tokio::spawn(async move { axum::serve(listener, router).await });
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/fapi/ws/{listen}"))
        .await
        .unwrap();

    let order = "/fapi/v1/order";
    let limit = |side: &str, extra: &str| {
        format!("symbol={PERP}&side={side}&type=LIMIT&price=60000&quantity=0.01{extra}")
    };
    // the socket looks for changes since it opened
    tokio::time::sleep(Duration::from_millis(200)).await;
    let placed = ok(signed(
        a,
        &long,
        "POST",
        order,
        &limit("BUY", "&newClientOrderId=bid-1"),
    )
    .await);
    assert_eq!(placed["status"], "NEW", "{placed}");
    assert_eq!(placed["clientOrderId"], "bid-1");
    assert_eq!(placed["positionSide"], "BOTH");
    let id = placed["orderId"].as_i64().unwrap();
    let by_id = ok(signed(
        a,
        &long,
        "GET",
        order,
        &format!("symbol={PERP}&orderId={id}"),
    )
    .await);
    assert_eq!(by_id["clientOrderId"], "bid-1");
    let open = ok(signed(a, &long, "GET", "/fapi/v1/openOrders", "").await);
    assert_eq!(open.as_array().unwrap().len(), 1, "{open}");

    // a fill reaches the stream as ORDER_TRADE_UPDATE and ACCOUNT_UPDATE
    ok(signed(a, &short, "POST", order, &limit("SELL", "")).await);
    let (mut filled, mut account) = (false, false);
    tokio::time::timeout(Duration::from_secs(15), async {
        while !(filled && account) {
            let Some(Ok(Message::Text(text))) = ws.next().await else {
                continue;
            };
            let event: Value = serde_json::from_str(&text).unwrap();
            match event["e"].as_str() {
                Some("ORDER_TRADE_UPDATE") if event["o"]["X"] == "FILLED" => {
                    assert_eq!(event["o"]["i"], id, "{event}");
                    assert_eq!(event["o"]["z"], "0.01000000", "{event}");
                    filled = true;
                }
                Some("ACCOUNT_UPDATE") => {
                    assert_eq!(event["a"]["P"][0]["s"], PERP, "{event}");
                    account = true;
                }
                _ => {}
            }
        }
    })
    .await
    .expect("the fill and the position on the stream");

    let trades = ok(signed(
        a,
        &long,
        "GET",
        "/fapi/v1/userTrades",
        &format!("symbol={PERP}"),
    )
    .await);
    assert_eq!(trades[0]["orderId"], id, "{trades}");
    assert_eq!(trades[0]["buyer"], true);
    assert_eq!(trades[0]["maker"], true);
    let risk = ok(signed(
        a,
        &long,
        "GET",
        "/fapi/v1/positionRisk",
        &format!("symbol={PERP}"),
    )
    .await);
    assert_eq!(risk[0]["positionAmt"], "0.01000000", "{risk}");
    assert_eq!(risk[0]["marginType"], "isolated", "the default");
    let short_risk = ok(signed(a, &short, "GET", "/fapi/v1/positionRisk", "").await);
    assert_eq!(short_risk[0]["positionAmt"], "-0.01000000", "{short_risk}");
    let history = ok(signed(
        a,
        &long,
        "GET",
        "/fapi/v1/allOrders",
        &format!("symbol={PERP}"),
    )
    .await);
    assert_eq!(history[0]["status"], "FILLED", "{history}");

    // cancel
    let resting = ok(signed(
        a,
        &long,
        "POST",
        order,
        &format!("symbol={PERP}&side=BUY&type=LIMIT&price=59000&quantity=0.01"),
    )
    .await);
    let gone = ok(signed(
        a,
        &long,
        "DELETE",
        order,
        &format!("symbol={PERP}&orderId={}", resting["orderId"]),
    )
    .await);
    assert_eq!(gone["status"], "CANCELED", "{gone}");

    // account settings: the margin type and the mode are locked by the position
    let leverage = ok(signed(
        a,
        &long,
        "POST",
        "/fapi/v1/leverage",
        &format!("symbol={PERP}&leverage=5"),
    )
    .await);
    assert_eq!(leverage["leverage"], 5, "{leverage}");
    assert!(leverage["maxNotionalValue"].is_string());
    let mode = "/fapi/v1/positionSide/dual";
    assert_eq!(
        ok(signed(a, &long, "GET", mode, "").await),
        json!({ "dualSidePosition": false })
    );
    ok(signed(a, &long, "POST", mode, "dualSidePosition=false").await);
    let r = signed(a, &long, "POST", mode, "dualSidePosition=true").await;
    assert!(r.status >= 400 && r.body["code"].is_i64(), "{:?}", r.body);
    ok(signed(
        a,
        &long,
        "POST",
        "/fapi/v1/marginType",
        &format!("symbol={PERP}&marginType=ISOLATED"),
    )
    .await);
    assert_compat(
        &signed(
            a,
            &long,
            "POST",
            "/fapi/v1/marginType",
            &format!("symbol={PERP}&marginType=CROSSED"),
        )
        .await,
        -4048,
        "margin type with a position",
    );
    let brackets = ok(signed(
        a,
        &long,
        "GET",
        "/fapi/v1/leverageBracket",
        &format!("symbol={PERP}"),
    )
    .await);
    assert_eq!(brackets[0]["symbol"], PERP, "{brackets}");
    assert!(brackets[0]["brackets"][0]["initialLeverage"].is_u64());

    for (method, query, code) in [
        (
            "POST",
            format!("symbol={PERP}&side=BUY&type=LIMIT&quantity=1"),
            -1102,
        ),
        (
            "POST",
            format!("symbol={PERP}&side=BUY&type=TRAILING&quantity=1"),
            -1116,
        ),
        (
            "POST",
            format!("symbol={PERP}&side=BUY&type=MARKET&quantity=1&positionSide=LONG"),
            -4061,
        ),
        ("GET", format!("symbol={PERP}&orderId=999999"), -2013),
        ("DELETE", format!("symbol={PERP}&orderId=999999"), -2011),
    ] {
        let r = signed(a, &long, method, order, &query).await;
        assert_compat(&r, code, &query);
    }

    ok(send(a, "DELETE", &with_key, &header, None).await);
    assert_compat(
        &send(a, "PUT", &with_key, &header, None).await,
        -1125,
        "a closed key",
    );
    server.abort();
    x.stop().await;
}
