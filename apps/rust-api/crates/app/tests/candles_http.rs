//! OXB-15.37 (MKD-10, MKD-11, ENG-444): `GET /v1/candles` through the real router: the public
//! shape, oldest first over `[from, to)`, and the 422 refusals.
//!
//! It needs `TEST_DATABASE_URL` and is skipped without it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod admin_common;

use admin_common::app_with;
use serde_json::json;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn candles_answer_their_window_and_refuse_a_bad_query() {
    let Some(own) = oxb_kernel_testkit::isolated_db().await else {
        eprintln!("skipped: TEST_DATABASE_URL not set");
        return;
    };
    let a = app_with(&[("DATABASE_URL", own.url())]).await.unwrap();
    // 2026-12-10T00:00:00Z
    const T0: i64 = 1_796_860_800_000;
    for (minute, close) in [(1_i64, 102), (0, 101), (2, 103)] {
        let at = T0 + minute * 60_000;
        sqlx::query(
            "INSERT INTO candles (kind, symbol, \"interval\", open_time, open, high, low, close, \
             volume, trades, first_ts_ms, last_ts_ms) VALUES ('market', 'BTCUSDT', '1m', \
             to_timestamp($1::double precision / 1000), 100, 110, 90, $2, 2, 1, $1, $1)",
        )
        .bind(at)
        .bind(close)
        .execute(a.pool())
        .await
        .unwrap();
    }
    let path = |query: String| format!("/v1/candles?symbol=BTCUSDT&{query}");

    // public; `to` is exclusive
    let to = T0 + 120_000;
    let r = a
        .call(
            "GET",
            &path(format!("interval=1m&from={T0}&to={to}")),
            None,
            None,
        )
        .await;
    assert_eq!(r.status, 200, "{:?}", r.body);
    assert_eq!(r.body["symbol"], "BTCUSDT");
    assert_eq!(r.body["interval"], "1m");
    assert_eq!(r.body["kind"], "market");
    let candles = r.body["candles"].as_array().unwrap();
    assert_eq!(candles.len(), 2, "{:?}", r.body);
    assert_eq!(
        candles[0],
        json!({
            "time": T0 / 1000, "open": 100.0, "high": 110.0, "low": 90.0,
            "close": 101.0, "volume": 2.0
        })
    );
    assert_eq!(candles[1]["close"], 102.0);

    let r = a
        .call(
            "GET",
            &path(format!("interval=1m&kind=index&from={T0}&to={to}")),
            None,
            None,
        )
        .await;
    assert_eq!(r.body["candles"], json!([]), "no index series");

    for query in [
        format!("interval=2m&from={T0}&to={to}"),
        format!("interval=1m&from={to}&to={T0}"),
        format!("interval=1m&from=0&to={to}"),
        format!("interval=1m&from={T0}"),
    ] {
        let r = a.call("GET", &path(query.clone()), None, None).await;
        assert_eq!(
            (r.status, r.code()),
            (422, "VALIDATION_FAILED"),
            "{query}: {:?}",
            r.body
        );
    }
    a.pool().close().await;
    own.drop_database().await;
}
