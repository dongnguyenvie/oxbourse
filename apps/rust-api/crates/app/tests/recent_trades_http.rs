//! OXB-15.50 (MKD-31, ENG-444): `GET /v1/recent-trades` through the real router: the snapshot
//! of the fills the feeds read from the event log, spot and perp, in the shape of the stream
//! frames.
//!
//! It needs `TEST_DATABASE_URL` and is skipped without it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod admin_common;

use std::time::Duration;

use admin_common::{App, app_with_background};
use oxb_engine_matching::codec::encode_batch;
use oxb_engine_matching::{
    Asset, Event, EventBatch, Fee, Lots, MemberId, OrderId, Outcome, Side, Symbol, Ticks, Trade,
};
use oxb_infra_eventlog::Subject;
use serde_json::{Value, json};

fn fill(price: u64) -> Event {
    let fee = Fee {
        asset: Asset::Quote,
        amount: 0,
    };
    Event::Trade(Trade {
        maker_order: OrderId(1),
        maker_member: MemberId(1),
        taker_order: OrderId(2),
        taker_member: MemberId(2),
        taker_side: Side::Buy,
        price: Ticks(price),
        size: Lots(3),
        base: 0,
        quote: 0,
        maker_fee: fee,
        taker_fee: fee,
    })
}

async fn append(a: &App, engine: &str, symbol: &str, events: Vec<Event>) {
    let batch = EventBatch {
        seq: 1,
        symbol: Some(Symbol::new(symbol).unwrap()),
        outcome: Outcome::Events(events),
    };
    a.rt.deps
        .eventlog
        .append(
            &Subject::evt(engine, 0).unwrap(),
            &format!("{engine}-{symbol}"),
            &encode_batch(&batch).unwrap(),
            None,
        )
        .await
        .unwrap();
}

/// The trades of `symbol` once the feed has read `count` of them.
async fn trades(a: &App, symbol: &str, count: usize) -> Vec<Value> {
    let path = format!("/v1/recent-trades?symbol={symbol}");
    for _ in 0..100 {
        let r = a.call("GET", &path, None, None).await;
        assert_eq!(r.status, 200, "{:?}", r.body);
        assert_eq!(r.body["symbol"], symbol);
        let rows = r.body["trades"].as_array().unwrap();
        if rows.len() == count {
            return rows.clone();
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("{symbol}: never {count} trades");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn recent_trades_answer_the_last_fills_of_a_spot_or_perp_market() {
    let Some(own) = oxb_kernel_testkit::isolated_db().await else {
        eprintln!("skipped: TEST_DATABASE_URL not set");
        return;
    };
    let pairs = [
        ("DATABASE_URL", own.url()),
        ("ENGINE_SHARDS", "ETHUSDT=0,ETHUSDTPERP=0"),
    ];
    let (a, feeds) = app_with_background(&pairs, &["marketdata"]).await.unwrap();

    // public; a market that has not traded has an empty list
    assert_eq!(trades(&a, "ETHUSDT", 0).await, Vec::<Value>::new());

    // one trade is enough to be in the snapshot, with no socket open when it happened
    append(&a, "spot", "ETHUSDT", vec![fill(250_000)]).await;
    assert_eq!(
        trades(&a, "ETHUSDT", 1).await,
        vec![json!({ "id": 1, "price": "250000", "qty": "3", "side": "buy" })]
    );

    // the last 50, oldest first
    append(&a, "perp", "ETHUSDTPERP", (1..=60).map(fill).collect()).await;
    let perp = trades(&a, "ETHUSDTPERP", 50).await;
    assert_eq!((&perp[0]["id"], &perp[49]["id"]), (&json!(11), &json!(60)));

    for path in ["/v1/recent-trades", "/v1/recent-trades?symbol=eth-usdt"] {
        let r = a.call("GET", path, None, None).await;
        assert_eq!(r.status, 422, "{path}: {:?}", r.body);
    }

    feeds.iter().for_each(tokio::task::JoinHandle::abort);
    a.pool().close().await;
    own.drop_database().await;
}
