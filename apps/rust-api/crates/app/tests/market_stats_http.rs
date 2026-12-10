//! SPT-31 / FUT-24 (OXB-15.42): the public market lists carry each market's last 24 hours (change,
//! high, low, volume) with no session, `null` for a market that did not trade.
//!
//! Runs on a database of its own (`isolated_db`). Needs `TEST_DATABASE_URL`, skipped when unset.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod admin_common;

use admin_common::{App, app_with};
use serde_json::{Value, json};
use uuid::Uuid;

const ETH: &str = "0192a000-0000-7000-8000-000000000001";
const USDC: &str = "0192a000-0000-7000-8000-000000000003";

/// `(minutes ago, price, quantity)`: the first is outside the window.
const FILLS: [(i32, &str, &str); 4] = [
    (25 * 60, "500", "9"),
    (120, "100", "1"),
    (60, "120", "2"),
    (10, "110", "0.5"),
];

fn expected() -> Value {
    json!({
        "priceChangePct": "10.00", "high": "120", "low": "100",
        "volume": "3.5", "quoteVolume": "395"
    })
}

fn market<'a>(body: &'a Value, symbol: &str) -> &'a Value {
    body["markets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["symbol"] == symbol)
        .unwrap_or_else(|| panic!("{symbol} is not listed: {body}"))
}

async fn spot(app: &App) {
    for symbol in ["STATSUSDC", "QUIETUSDC"] {
        sqlx::query(
            "INSERT INTO spot_markets (symbol, base_asset_id, quote_asset_id, base_scale, \
             quote_scale, tick_size, step_size) VALUES ($1, $2::uuid, $3::uuid, 18, 6, 0.01, 0.001)",
        )
        .bind(symbol)
        .bind(ETH)
        .bind(USDC)
        .execute(app.pool())
        .await
        .unwrap();
    }
    for (i, (ago, price, qty)) in FILLS.into_iter().enumerate() {
        sqlx::query(
            "INSERT INTO spot_trades (shard, seq, event_index, symbol, maker_order_id, \
             taker_order_id, maker_member_id, taker_member_id, taker_side, price, quantity, \
             quote_quantity, maker_fee, maker_fee_asset_id, taker_fee, taker_fee_asset_id, \
             created_at) VALUES (0, $1, 0, 'STATSUSDC', 1, 2, $2, $2, 'buy', $3::numeric, \
             $4::numeric, $3::numeric * $4::numeric, 0, $2, 0, $2, now() - make_interval(mins => $5))",
        )
        .bind(i64::try_from(i).unwrap() + 1)
        .bind(Uuid::new_v4())
        .bind(price)
        .bind(qty)
        .bind(ago)
        .execute(app.pool())
        .await
        .unwrap();
    }
}

async fn futures(app: &App) {
    for symbol in ["STATSPERP", "QUIETPERP"] {
        sqlx::query(
            "INSERT INTO futures_markets (symbol, base_code, settle_asset_id, settle_code, \
             settle_scale, tick_size, step_size, min_notional) \
             VALUES ($1, 'ETH', $2::uuid, 'USDC', 6, 0.1, 0.001, 5)",
        )
        .bind(symbol)
        .bind(USDC)
        .execute(app.pool())
        .await
        .unwrap();
    }
    // the stream fills, then an ADL reduction (null shard) that is no market trade (RSK-52)
    let adl = [(5, "900", "7")];
    for (i, (ago, price, qty)) in FILLS.into_iter().chain(adl).enumerate() {
        let is_adl = i == FILLS.len();
        let seq = (!is_adl).then(|| i64::try_from(i).unwrap() + 1);
        sqlx::query(
            "INSERT INTO futures_trades (shard, seq, event_index, symbol, maker_order_id, \
             taker_order_id, maker_member_id, taker_member_id, taker_side, price, quantity, \
             quote_quantity, maker_fee, taker_fee, maker_realized_pnl, taker_realized_pnl, \
             adl_key, created_at) VALUES (CASE WHEN $1::bigint IS NULL THEN NULL ELSE 0 END, $1, \
             CASE WHEN $1::bigint IS NULL THEN NULL ELSE 0 END, 'STATSPERP', 1, 2, $2, $2, 'buy', \
             $3::numeric, $4::numeric, $3::numeric * $4::numeric, 0, 0, 0, 0, $5, \
             now() - make_interval(mins => $6))",
        )
        .bind(seq)
        .bind(Uuid::new_v4())
        .bind(price)
        .bind(qty)
        .bind(is_adl.then_some("adl:test"))
        .bind(ago)
        .execute(app.pool())
        .await
        .unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn public_market_lists_carry_the_last_24_hours() {
    let Some(own) = oxb_kernel_testkit::isolated_db().await else {
        eprintln!("skipped: set TEST_DATABASE_URL");
        return;
    };
    let app = app_with(&[
        ("DATABASE_URL", own.url()),
        ("AUTH_OTP_SECRET", "otp-secret-otp-secret-otp-secret"),
        ("SMTP_HOST", ""),
    ])
    .await
    .unwrap();
    spot(&app).await;
    futures(&app).await;

    for (path, traded, quiet) in [
        ("/v1/spot/markets", "STATSUSDC", "QUIETUSDC"),
        ("/v1/futures/markets", "STATSPERP", "QUIETPERP"),
    ] {
        // no token
        let r = app.call("GET", path, None, None).await;
        assert_eq!(r.status, 200, "{path}: {:?}", r.body);
        assert_eq!(market(&r.body, traded)["stats24h"], expected(), "{path}");
        let quiet = market(&r.body, quiet);
        assert!(
            quiet.as_object().unwrap().contains_key("stats24h"),
            "{path}: {quiet}"
        );
        assert_eq!(quiet["stats24h"], Value::Null, "{path}");
    }

    app.pool().close().await;
    own.drop_database().await;
}
