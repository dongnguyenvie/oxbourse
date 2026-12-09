//! Shared driver suite (feature `contract`): every [`crate::IndexLog`] driver runs the same cases
//! (ENG-441). Each case takes a fresh log from `make` and its own symbol, so cases never share
//! a subject.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::future::Future;
use std::pin::Pin;
use std::str::FromStr;

use rust_decimal::Decimal;

use crate::{IndexError, IndexLog, IndexTick, SourcePrice, SourceStatus};

/// Builds a fresh index log.
pub type Make<'a> =
    &'a (dyn Fn() -> Pin<Box<dyn Future<Output = Box<dyn IndexLog>> + Send>> + Sync);

/// A tick of `symbol` at `at_ms`, priced `price`.
#[must_use]
pub fn tick(symbol: &str, at_ms: i64, price: &str) -> IndexTick {
    let price = Decimal::from_str(price).unwrap();
    IndexTick {
        id: IndexTick::event_id(symbol, at_ms),
        symbol: symbol.to_owned(),
        at_ms,
        price,
        degraded: false,
        sources: vec![SourcePrice {
            source: "alpha".into(),
            price,
            ts_ms: at_ms - 10,
            status: SourceStatus::Used,
        }],
    }
}

/// An appended tick is read back whole by `latest` and `first_at_or_after`.
pub async fn append_then_read(make: Make<'_>, symbol: &str) {
    let log = make().await;
    assert_eq!(log.latest(symbol).await.unwrap(), None);
    assert_eq!(log.first_at_or_after(symbol, 0).await.unwrap(), None);
    let t = tick(symbol, 1000, "64000.1");
    log.append(&t).await.unwrap();
    assert_eq!(log.latest(symbol).await.unwrap(), Some(t.clone()));
    assert_eq!(
        log.first_at_or_after(symbol, 1000).await.unwrap(),
        Some(t.clone())
    );
    assert_eq!(log.first_at_or_after(symbol, 1).await.unwrap(), Some(t));
    assert_eq!(log.first_at_or_after(symbol, 1001).await.unwrap(), None);
}

/// A tick appended twice is stored once (EXC-26): the log still has the first one as its last.
pub async fn append_is_idempotent(make: Make<'_>, symbol: &str) {
    let log = make().await;
    let t1 = tick(symbol, 1000, "1");
    let t2 = tick(symbol, 1250, "2");
    log.append(&t1).await.unwrap();
    log.append(&t2).await.unwrap();
    log.append(&t1).await.unwrap();
    log.append(&t2).await.unwrap();
    assert_eq!(log.latest(symbol).await.unwrap(), Some(t2.clone()));
    // Stored once: the tick after t1 is t2, not t1 again.
    assert_eq!(log.first_at_or_after(symbol, 1001).await.unwrap(), Some(t2));
}

/// `first_at_or_after` finds the first tick at or after a time over many ticks, with gaps.
pub async fn first_at_or_after_searches(make: Make<'_>, symbol: &str) {
    let log = make().await;
    // Grid of 250 ms with a gap between 5_000 and 9_000.
    let times: Vec<i64> = (0..=20)
        .map(|i| i * 250)
        .chain((36..=60).map(|i| i * 250))
        .collect();
    for (i, at) in times.iter().enumerate() {
        log.append(&tick(symbol, *at, &(i + 1).to_string()))
            .await
            .unwrap();
    }
    for probe in [
        0, 1, 249, 250, 251, 4_999, 5_000, 5_001, 8_999, 9_000, 9_001, 14_999,
    ] {
        let want = times.iter().copied().find(|t| *t >= probe);
        let got = log
            .first_at_or_after(symbol, probe)
            .await
            .unwrap()
            .map(|t| t.at_ms);
        assert_eq!(got, want, "probe {probe}");
    }
    assert_eq!(log.first_at_or_after(symbol, 15_001).await.unwrap(), None);
    assert_eq!(log.latest(symbol).await.unwrap().unwrap().at_ms, 15_000);
}

/// Symbols are separate series; one outside `A-Z0-9` is refused.
pub async fn symbols_are_separate(make: Make<'_>, a: &str, b: &str) {
    let log = make().await;
    log.append(&tick(a, 1000, "1")).await.unwrap();
    assert_eq!(log.latest(b).await.unwrap(), None);
    log.append(&tick(b, 500, "2")).await.unwrap();
    assert_eq!(log.latest(a).await.unwrap().unwrap().at_ms, 1000);
    assert_eq!(log.latest(b).await.unwrap().unwrap().at_ms, 500);
    assert!(matches!(
        log.latest("btc-usdt").await,
        Err(IndexError::InvalidSymbol(_))
    ));
    assert!(matches!(
        log.append(&tick("bad symbol", 1, "1")).await,
        Err(IndexError::InvalidSymbol(_))
    ));
}
