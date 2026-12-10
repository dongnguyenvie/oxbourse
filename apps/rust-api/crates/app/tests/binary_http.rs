//! HTTP matrix of OXB-5 (BIN-16, BIN-21, BIN-24, XAD-20..24) on the booted app (memory drivers, a
//! Postgres migrated by `oxb_bin_cli migrate` through `TEST_DATABASE_URL`, skipped when unset):
//! `listBinaryRounds`, `placeBinaryOrder`, `listMyBinaryOrders` and the staff operations, their success
//! shapes and problem codes. Rounds are seeded straight in Postgres on a symbol of each test, so the
//! scheduler is not involved; settlement is covered by `binary_flows.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod admin_common;
mod binary_common;

use admin_common::*;
use binary_common::*;
use chrono::{Duration, Utc};
use oxb_mod_binary::ledger_port::{Book, Uuid};
use serde_json::{Value, json};

macro_rules! app {
    () => {
        match app().await {
            Some(a) => a,
            None => {
                eprintln!("skipped: set TEST_DATABASE_URL (after `oxb_bin_cli migrate`)");
                return;
            }
        }
    };
}

fn order_body(code: &str, round: Uuid, side: &str, stake: &str, key: &str) -> Value {
    json!({"symbol": code, "roundId": round, "side": side, "stake": stake, "idempotencyKey": key})
}

#[tokio::test]
async fn binary_rounds_http() {
    let a = app!();
    let (sym, code) = symbol(&a).await;
    let now = Utc::now();
    let settled = round(&a, sym, now - Duration::seconds(300), "settled").await;
    let open = round(&a, sym, now - Duration::seconds(10), "open").await;
    let next = round(&a, sym, now + Duration::seconds(50), "scheduled").await;

    // public: no token; newest opens_at first
    let r = a
        .call(
            "GET",
            &format!("/v1/binary/rounds?symbol={code}"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let ids: Vec<&str> = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [next.to_string(), open.to_string(), settled.to_string()]
    );
    let item = &r.body["data"][2];
    assert_eq!(
        keys(item),
        set(&[
            "id",
            "symbol",
            "status",
            "opensAt",
            "locksAt",
            "settlesAt",
            "payoutRate",
            "openPrice",
            "openTickId",
            "closePrice",
            "closeTickId",
            "upStake",
            "downStake"
        ])
    );
    assert_eq!(item["symbol"], code);
    assert_eq!(item["status"], "settled");
    // prices are decimal strings without trailing zeros (BIN-24)
    assert_eq!(item["openPrice"], "64000.1");
    assert_eq!(item["closePrice"], "64010.5");
    assert_eq!(item["openTickId"], "index.BTCUSDT.1");
    assert_eq!(item["upStake"], "0");
    // not fixed yet: null
    assert_eq!(r.body["data"][1]["openPrice"], Value::Null);
    assert_eq!(r.body["data"][1]["closeTickId"], Value::Null);

    // status filter
    let r = a
        .call(
            "GET",
            &format!("/v1/binary/rounds?symbol={code}&status=open"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body["data"].as_array().unwrap().len(), 1);
    assert_eq!(r.body["data"][0]["id"], open.to_string());

    // paging on first / after
    let r = a
        .call(
            "GET",
            &format!("/v1/binary/rounds?symbol={code}&first=2"),
            None,
            None,
        )
        .await;
    assert_eq!(r.body["data"].as_array().unwrap().len(), 2);
    assert_eq!(r.body["pageInfo"]["hasNextPage"], true);
    let cursor = r.body["pageInfo"]["endCursor"].as_str().unwrap().to_owned();
    let r = a
        .call(
            "GET",
            &format!("/v1/binary/rounds?symbol={code}&first=2&after={cursor}"),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["data"][0]["id"], settled.to_string());
    assert_eq!(r.body["pageInfo"]["hasNextPage"], false);

    // problems
    for q in ["first=0", "first=101", "status=bogus", "after=not-a-cursor"] {
        let r = a
            .call("GET", &format!("/v1/binary/rounds?{q}"), None, None)
            .await;
        assert!(
            (400..500).contains(&r.status),
            "{q}: {} {:?}",
            r.status,
            r.body
        );
        assert!(
            r.content_type.starts_with("application/problem+json"),
            "{q}"
        );
    }
    let r = a.call("GET", "/v1/binary/rounds?first=0", None, None).await;
    assert_eq!((r.status, r.code()), (422, "VALIDATION_FAILED"));
    // an unknown symbol is an empty page
    let r = a
        .call("GET", "/v1/binary/rounds?symbol=ZZ-ZZ-1M", None, None)
        .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body["data"], json!([]));
    done(&a, sym).await;
}

#[tokio::test]
async fn place_binary_order_http() {
    let a = app!();
    let (sym, code) = symbol(&a).await;
    let now = Utc::now();
    let open = round(&a, sym, now - Duration::seconds(10), "open").await;
    let settled = round(&a, sym, now - Duration::seconds(300), "settled").await;
    let (id, token) = member(&a).await;
    fund(&a, &id, Book::Real, 1_000).await;
    let t = Some(token.as_str());

    // a member operation
    let r = a
        .call(
            "POST",
            "/v1/binary/orders",
            None,
            body(order_body(&code, open, "UP", "10", "k1")),
        )
        .await;
    assert_eq!(r.status, 401, "{:?}", r.body);

    // accepted: the order, with the round's payout rate
    let r = a
        .call(
            "POST",
            "/v1/binary/orders",
            t,
            body(order_body(&code, open, "UP", "100", "k1")),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(
        keys(&r.body),
        set(&[
            "id",
            "symbol",
            "roundId",
            "side",
            "stake",
            "payoutRate",
            "status",
            "book",
            "createdAt",
            "replayed"
        ])
    );
    assert_eq!(r.body["symbol"], code);
    assert_eq!(r.body["roundId"], open.to_string());
    assert_eq!(r.body["side"], "UP");
    assert_eq!(r.body["stake"], "100");
    assert_eq!(r.body["payoutRate"], "0.8500");
    assert_eq!(r.body["status"], "open");
    assert_eq!(r.body["book"], "real");
    assert_eq!(r.body["replayed"], false);
    let first = r.body["id"].clone();

    // the same key and order: the first result, replayed
    let r = a
        .call(
            "POST",
            "/v1/binary/orders",
            t,
            body(order_body(&code, open, "UP", "100", "k1")),
        )
        .await;
    assert_eq!(r.status, 200);
    assert_eq!(
        (r.body["id"].clone(), r.body["replayed"].clone()),
        (first, json!(true))
    );
    // another order on the key
    let r = a
        .call(
            "POST",
            "/v1/binary/orders",
            t,
            body(order_body(&code, open, "DOWN", "100", "k1")),
        )
        .await;
    assert_eq!((r.status, r.code()), (409, "IDEMPOTENCY_CONFLICT"));

    // problems of the body
    let bad: Vec<(Value, u16, &str)> = vec![
        (
            order_body(&code, open, "UP", "0", "k2"),
            422,
            "VALIDATION_FAILED",
        ),
        (
            order_body(&code, open, "UP", "-5", "k2"),
            422,
            "VALIDATION_FAILED",
        ),
        (
            order_body(&code, open, "UP", "1.5", "k2"),
            422,
            "VALIDATION_FAILED",
        ),
        (
            order_body(&code, open, "UP", "+5", "k2"),
            422,
            "VALIDATION_FAILED",
        ),
        (
            order_body(&code, open, "UP", "10", ""),
            422,
            "VALIDATION_FAILED",
        ),
        (
            order_body(&code, open, "UP", "10", &"k".repeat(129)),
            422,
            "VALIDATION_FAILED",
        ),
        (
            order_body(&code, open, "UP", "10", "tab\tkey"),
            422,
            "VALIDATION_FAILED",
        ),
        (
            json!({"symbol": code, "roundId": "nope", "side": "UP", "stake": "10", "idempotencyKey": "k2"}),
            422,
            "VALIDATION_FAILED",
        ),
        (
            order_body(&code, Uuid::now_v7(), "UP", "10", "k2"),
            404,
            "NOT_FOUND",
        ),
        (
            order_body("BTC-USDT-1M", open, "UP", "10", "k2"),
            404,
            "NOT_FOUND",
        ),
        (
            order_body(&code, settled, "UP", "10", "k2"),
            409,
            "ROUND_NOT_OPEN",
        ),
        (
            order_body(&code, open, "UP", "9", "k2"),
            422,
            "STAKE_OUT_OF_LIMITS",
        ),
        (
            order_body(&code, open, "UP", "1000001", "k2"),
            422,
            "STAKE_OUT_OF_LIMITS",
        ),
        (
            order_body(&code, open, "DOWN", "901", "k2"),
            422,
            "INSUFFICIENT_FUNDS",
        ),
    ];
    for (b, status, code_want) in bad {
        let r = a
            .call("POST", "/v1/binary/orders", t, body(b.clone()))
            .await;
        assert_eq!(
            (r.status, r.code()),
            (status, code_want),
            "{b} → {:?}",
            r.body
        );
        assert!(r.content_type.starts_with("application/problem+json"));
    }
    // a side or a field outside the contract is refused before the use case
    for b in [
        json!({"symbol": code, "roundId": open, "side": "SIDEWAYS", "stake": "10", "idempotencyKey": "k3"}),
        json!({"symbol": code, "roundId": open, "side": "UP", "stake": "10", "idempotencyKey": "k3", "x": 1}),
        json!({"symbol": code, "roundId": open, "side": "UP", "stake": "10", "idempotencyKey": "k3", "book": "demo"}),
    ] {
        let r = a
            .call("POST", "/v1/binary/orders", t, body(b.clone()))
            .await;
        assert!((400..500).contains(&r.status), "{b} → {}", r.status);
    }
    // the refused orders took nothing: 1 000 − 100 left
    let r = a
        .call(
            "POST",
            "/v1/binary/orders",
            t,
            body(order_body(&code, open, "DOWN", "900", "k4")),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    // paper book: its own wallet (empty here)
    let mut b = order_body(&code, open, "UP", "10", "k5");
    b["book"] = json!("paper");
    let r = a.call("POST", "/v1/binary/orders", t, body(b)).await;
    assert_eq!((r.status, r.code()), (422, "INSUFFICIENT_FUNDS"));
    done(&a, sym).await;
}

#[tokio::test]
async fn my_binary_orders_http() {
    let a = app!();
    let (sym, code) = symbol(&a).await;
    let open = round(&a, sym, Utc::now() - Duration::seconds(10), "open").await;
    let (id, token) = member(&a).await;
    let (_, other) = member(&a).await;
    fund(&a, &id, Book::Real, 1_000).await;
    fund(&a, &id, Book::Paper, 1_000).await;
    let t = Some(token.as_str());
    let mut placed = vec![];
    for (i, book) in ["real", "real", "paper"].iter().enumerate() {
        let mut b = order_body(&code, open, "DOWN", "10", &format!("m{i}"));
        b["book"] = json!(book);
        let r = a.call("POST", "/v1/binary/orders", t, body(b)).await;
        assert_eq!(r.status, 200, "{:?}", r.body);
        placed.push(r.body["id"].as_str().unwrap().to_owned());
    }

    let r = a.call("GET", "/v1/binary/orders", None, None).await;
    assert_eq!(r.status, 401);
    // real by default, newest first
    let r = a.call("GET", "/v1/binary/orders", t, None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let ids: Vec<&str> = r.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [placed[1].as_str(), placed[0].as_str()]);
    let item = &r.body["data"][0];
    assert_eq!(
        keys(item),
        set(&[
            "id",
            "symbol",
            "roundId",
            "side",
            "stake",
            "payoutRate",
            "status",
            "payout",
            "book",
            "createdAt",
            "settledAt",
            "roundStatus",
            "locksAt",
            "settlesAt",
            "openPrice",
            "closePrice"
        ])
    );
    assert_eq!(item["payout"], Value::Null, "null while open");
    assert_eq!(item["roundStatus"], "open");
    assert_eq!(item["book"], "real");
    // paper
    let r = a.call("GET", "/v1/binary/orders?book=paper", t, None).await;
    assert_eq!(r.body["data"].as_array().unwrap().len(), 1);
    assert_eq!(r.body["data"][0]["id"], placed[2]);
    // filters and paging
    let r = a
        .call(
            "GET",
            &format!("/v1/binary/orders?symbol={code}&status=open&first=1"),
            t,
            None,
        )
        .await;
    assert_eq!(r.body["data"].as_array().unwrap().len(), 1);
    assert_eq!(r.body["pageInfo"]["hasNextPage"], true);
    let r = a.call("GET", "/v1/binary/orders?status=won", t, None).await;
    assert_eq!(r.body["data"], json!([]));
    // another member sees none of them
    let r = a
        .call("GET", "/v1/binary/orders", Some(other.as_str()), None)
        .await;
    assert_eq!(r.body["data"], json!([]));
    for q in ["first=0", "first=101", "book=demo", "status=bogus"] {
        let r = a
            .call("GET", &format!("/v1/binary/orders?{q}"), t, None)
            .await;
        assert!((400..500).contains(&r.status), "{q}: {}", r.status);
    }
    done(&a, sym).await;
}

#[tokio::test]
async fn admin_binary_symbols_http() {
    let a = app!();
    let (sym, code) = symbol(&a).await;
    let admin = a.staff("admin").await;
    let moderator = a.staff("moderator").await;
    let (_, member_token) = member(&a).await;

    let r = a.call("GET", "/v1/admin/binary/symbols", None, None).await;
    assert_eq!(r.status, 401);
    let r = a
        .call("GET", "/v1/admin/binary/symbols", Some(&member_token), None)
        .await;
    assert_eq!(r.status, 401, "a member token is not a staff token");
    for staff in [&admin, &moderator] {
        let r = a
            .call("GET", "/v1/admin/binary/symbols", Some(&staff.token), None)
            .await;
        assert_eq!(r.status, 200, "{} {:?}", staff.role, r.body);
        let mine = r.body["symbols"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["code"] == code)
            .unwrap()
            .clone();
        assert_eq!(
            keys(&mine),
            set(&[
                "id",
                "code",
                "indexSymbol",
                "roundSeconds",
                "payoutRate",
                "minStake",
                "maxStake",
                "maxExposure",
                "enabled",
                "updatedAt"
            ])
        );
        assert_eq!(mine["id"], sym.to_string());
        assert_eq!(mine["payoutRate"], "0.8500");
        assert_eq!(mine["roundSeconds"], 60);
    }
    // the seeded symbols (BIN-18)
    let r = a
        .call("GET", "/v1/admin/binary/symbols", Some(&admin.token), None)
        .await;
    let codes: Vec<&str> = r.body["symbols"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["code"].as_str().unwrap())
        .collect();
    for seeded in ["BTC-USDT-1M", "BTC-USDT-5M", "ETH-USDT-1M", "ETH-USDT-5M"] {
        assert!(codes.contains(&seeded), "{seeded}");
    }
    done(&a, sym).await;
}

#[tokio::test]
async fn admin_update_binary_symbol_http() {
    let a = app!();
    let (sym, _) = symbol(&a).await;
    let admin = a.staff("admin").await;
    let moderator = a.staff("moderator").await;
    let path = format!("/v1/admin/binary/symbols/{sym}");

    // a moderator is refused and the refusal audited (ADM-6)
    let r = a
        .call(
            "PATCH",
            &path,
            Some(&moderator.token),
            body(json!({"payoutRate": "0.9"})),
        )
        .await;
    assert_eq!((r.status, r.code()), (403, "PERMISSION_REQUIRED"));
    let denied: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM admin_audit_events WHERE actor_id = $1::uuid AND action = 'permission_denied'",
    )
    .bind(&moderator.id)
    .fetch_one(a.pool())
    .await
    .unwrap();
    assert_eq!(denied, 1);

    let r = a
        .call(
            "PATCH",
            &path,
            Some(&admin.token),
            body(json!({"payoutRate": "0.9", "maxExposure": "5000", "enabled": false})),
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["symbol"]["payoutRate"], "0.9000");
    assert_eq!(r.body["symbol"]["maxExposure"], "5000");
    assert_eq!(r.body["symbol"]["enabled"], false);
    assert_eq!(r.body["symbol"]["minStake"], "10", "unchanged fields stay");
    let audited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM admin_audit_events WHERE entity_id = $1 AND action = 'binary_symbol_update'",
    )
    .bind(sym.to_string())
    .fetch_one(a.pool())
    .await
    .unwrap();
    assert_eq!(audited, 1);

    for b in [
        json!({"payoutRate": "1.5"}),
        json!({"payoutRate": "0"}),
        json!({"payoutRate": "0.85001"}),
        json!({"payoutRate": "abc"}),
        json!({"minStake": "0"}),
        json!({"minStake": "2000000"}),
        json!({"maxStake": "-1"}),
    ] {
        let r = a
            .call("PATCH", &path, Some(&admin.token), body(b.clone()))
            .await;
        assert_eq!((r.status, r.code()), (422, "VALIDATION_FAILED"), "{b}");
    }
    let r = a
        .call(
            "PATCH",
            &path,
            Some(&admin.token),
            body(json!({"code": "X"})),
        )
        .await;
    assert!((400..500).contains(&r.status), "unknown field");
    let r = a
        .call(
            "PATCH",
            &format!("/v1/admin/binary/symbols/{}", Uuid::now_v7()),
            Some(&admin.token),
            body(json!({"enabled": true})),
        )
        .await;
    assert_eq!((r.status, r.code()), (404, "NOT_FOUND"));
    let r = a
        .call(
            "PATCH",
            "/v1/admin/binary/symbols/not-a-uuid",
            Some(&admin.token),
            body(json!({"enabled": true})),
        )
        .await;
    assert_eq!(r.status, 404);
    done(&a, sym).await;
}

#[tokio::test]
async fn admin_binary_rounds_http() {
    let a = app!();
    let (sym, code) = symbol(&a).await;
    let now = Utc::now();
    let settled = round(&a, sym, now - Duration::seconds(300), "settled").await;
    let open = round(&a, sym, now - Duration::seconds(10), "open").await;
    let admin = a.staff("admin").await;
    let t = Some(admin.token.as_str());

    let r = a.call("GET", "/v1/admin/binary/rounds", None, None).await;
    assert_eq!(r.status, 401);
    let r = a
        .call(
            "GET",
            &format!("/v1/admin/binary/rounds?symbol={code}"),
            t,
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    let data = r.body["data"].as_array().unwrap();
    assert_eq!(data.len(), 2);
    assert_eq!(data[0]["id"], open.to_string());
    assert_eq!(data[1]["id"], settled.to_string());
    assert_eq!(
        keys(&data[1]),
        set(&[
            "id",
            "symbol",
            "status",
            "opensAt",
            "locksAt",
            "settlesAt",
            "payoutRate",
            "openPrice",
            "closePrice",
            "upStake",
            "downStake",
            "upPotential",
            "downPotential"
        ])
    );
    let r = a
        .call(
            "GET",
            &format!("/v1/admin/binary/rounds?symbol={code}&status=settled"),
            t,
            None,
        )
        .await;
    assert_eq!(r.body["data"].as_array().unwrap().len(), 1);
    let r = a
        .call("GET", "/v1/admin/binary/rounds?status=bogus", t, None)
        .await;
    assert_eq!((r.status, r.code()), (422, "VALIDATION_FAILED"));
    // a page size outside 1..=100 is refused, never clamped (ENG-61)
    for first in [0, -1, 101] {
        let r = a
            .call(
                "GET",
                &format!("/v1/admin/binary/rounds?first={first}"),
                t,
                None,
            )
            .await;
        assert_eq!(
            (r.status, r.code()),
            (422, "VALIDATION_FAILED"),
            "first={first}"
        );
    }
    done(&a, sym).await;
}

#[tokio::test]
async fn admin_binary_pool_http() {
    let a = app!();
    let (sym, code) = symbol(&a).await;
    let now = Utc::now();
    let r0 = round(&a, sym, now - Duration::seconds(300), "settled").await;
    let r1 = round(&a, sym, now - Duration::seconds(10), "open").await;
    // two settled orders (one won 100 → 185, one lost 50) and one open of 7, in the real book;
    // one paper order that the real report leaves out
    for (round, status, stake, payout, book) in [
        (r0, "won", 100, Some(185), "real"),
        (r0, "lost", 50, Some(0), "real"),
        (r1, "open", 7, None, "real"),
        (r0, "won", 1000, Some(1850), "paper"),
    ] {
        sqlx::query(
            "INSERT INTO binary_orders (id, user_id, round_id, symbol_id, book, side, stake, \
             payout_rate, status, payout, idempotency_key, settled_at) \
             VALUES ($1, $2, $3, $4, $5, 'up', $6::numeric, 0.85, $7::binary_order_status, \
             $8::numeric, $9, $10)",
        )
        .bind(Uuid::now_v7())
        .bind(Uuid::now_v7())
        .bind(round)
        .bind(sym)
        .bind(book)
        .bind(stake.to_string())
        .bind(status)
        .bind(payout.map(|p: i32| p.to_string()))
        .bind(Uuid::now_v7().to_string())
        .bind(payout.map(|_| now))
        .execute(a.pool())
        .await
        .unwrap();
    }
    let admin = a.staff("admin").await;
    let t = Some(admin.token.as_str());

    let r = a.call("GET", "/v1/admin/binary/pool", None, None).await;
    assert_eq!(r.status, 401);
    let r = a.call("GET", "/v1/admin/binary/pool", t, None).await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(keys(&r.body), set(&["book", "since", "symbols", "total"]));
    assert_eq!(r.body["book"], "real");
    assert_eq!(r.body["total"]["symbol"], "ALL");
    let mine = r.body["symbols"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["symbol"] == code)
        .unwrap()
        .clone();
    assert_eq!(
        mine,
        json!({"symbol": code, "settledOrders": 2, "settledStake": "150", "paidOut": "185",
               "pnl": "-35", "openStake": "7"})
    );
    let r = a
        .call("GET", "/v1/admin/binary/pool?book=paper&days=1", t, None)
        .await;
    let mine = r.body["symbols"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["symbol"] == code)
        .unwrap()
        .clone();
    assert_eq!(mine["pnl"], "-850");
    for q in ["book=demo", "days=0", "days=3661"] {
        let r = a
            .call("GET", &format!("/v1/admin/binary/pool?{q}"), t, None)
            .await;
        assert_eq!((r.status, r.code()), (422, "VALIDATION_FAILED"), "{q}");
    }
    // leave no open order for the scheduler of other suites
    sqlx::query(
        "UPDATE binary_orders SET status = 'void', payout = stake, settled_at = now() \
         WHERE symbol_id = $1 AND status = 'open'",
    )
    .bind(sym)
    .execute(a.pool())
    .await
    .unwrap();
    done(&a, sym).await;
}

/// The module's operations, each under its tag (`binary`, `admin-binary` for staff), ENG-58.
#[tokio::test]
async fn router_operations() {
    let rt = oxb_app::Runtime::offline(oxb_app::offline_config().unwrap()).unwrap();
    let mods = oxb_app::modules::build(&rt.deps).unwrap();
    let binary = mods.iter().find(|m| m.name() == "binary").unwrap();
    let (_, doc) = oxb_kernel_http::OpenApiRouter::new()
        .nest("/v1", binary.router())
        .split_for_parts();
    let v = serde_json::to_value(&doc).unwrap();
    let mut ops = vec![];
    for (path, item) in v["paths"].as_object().unwrap() {
        for (method, op) in item.as_object().unwrap() {
            ops.push((
                method.clone(),
                path.clone(),
                op["operationId"].as_str().unwrap().to_owned(),
                op["tags"].to_string(),
            ));
        }
    }
    ops.sort();
    let op = |m: &str, p: &str, id: &str, tag: &str| {
        (
            m.to_owned(),
            p.to_owned(),
            id.to_owned(),
            json!([tag]).to_string(),
        )
    };
    let mut want = vec![
        op("post", "/v1/binary/orders", "placeBinaryOrder", "binary"),
        op("get", "/v1/binary/orders", "listMyBinaryOrders", "binary"),
        op("get", "/v1/binary/rounds", "listBinaryRounds", "binary"),
        op(
            "get",
            "/v1/admin/binary/symbols",
            "adminBinarySymbols",
            "admin-binary",
        ),
        op(
            "patch",
            "/v1/admin/binary/symbols/{id}",
            "adminUpdateBinarySymbol",
            "admin-binary",
        ),
        op(
            "get",
            "/v1/admin/binary/rounds",
            "adminListBinaryRounds",
            "admin-binary",
        ),
        op(
            "get",
            "/v1/admin/binary/pool",
            "adminBinaryPool",
            "admin-binary",
        ),
    ];
    want.sort();
    assert_eq!(ops, want);
    std::mem::forget(mods);
}
