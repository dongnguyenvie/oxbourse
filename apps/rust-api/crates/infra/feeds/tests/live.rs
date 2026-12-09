//! Opt-in live smoke tests: one per public trade feed, against the real endpoint (network, no key).
//! They confirm that the recorded formats are still current:
//! `cargo test -p oxb_infra_feeds --all-features --test live -- --ignored`.
#![cfg(feature = "all")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use oxb_infra_feeds::{PriceFeed, Tick};
use rust_decimal::Decimal;

/// The first trade of BTCUSDT or ETHUSDT within 60 s, checked for shape.
async fn first_tick<F: PriceFeed>(mut feed: F) -> Tick {
    feed.connect().await.expect("connect");
    let tick = tokio::time::timeout(Duration::from_secs(60), feed.next_tick())
        .await
        .expect("a trade within 60 s")
        .expect("no error")
        .expect("stream open");
    assert_eq!(tick.source, feed.source());
    assert!(
        ["BTCUSDT", "ETHUSDT"].contains(&tick.symbol.as_str()),
        "{tick:?}"
    );
    assert!(tick.price > Decimal::ZERO, "{tick:?}");
    let now = i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap();
    assert!(
        (now - tick.ts_ms).abs() < 10 * 60_000,
        "{tick:?} vs now {now}"
    );
    println!("{tick:?}");
    tick
}

const SYMBOLS: &[&str] = &["BTCUSDT", "ETHUSDT"];

#[tokio::test]
#[ignore = "live network"]
async fn live_kraken() {
    first_tick(oxb_infra_feeds::kraken::KrakenFeed::new(SYMBOLS)).await;
}

#[tokio::test]
#[ignore = "live network"]
async fn live_gate() {
    first_tick(oxb_infra_feeds::gate::GateFeed::new(SYMBOLS)).await;
}

#[tokio::test]
#[ignore = "live network"]
async fn live_kucoin() {
    first_tick(oxb_infra_feeds::kucoin::KucoinFeed::new(SYMBOLS)).await;
}

#[tokio::test]
#[ignore = "live network"]
async fn live_cryptocom() {
    first_tick(oxb_infra_feeds::cryptocom::CryptocomFeed::new(SYMBOLS)).await;
}

#[tokio::test]
#[ignore = "live network"]
async fn live_htx() {
    first_tick(oxb_infra_feeds::htx::HtxFeed::new(SYMBOLS)).await;
}
