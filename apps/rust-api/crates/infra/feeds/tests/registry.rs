//! The feed registry with every driver compiled in (MKD-6, MKD-8).
#![cfg(feature = "all")]
#![allow(clippy::unwrap_used)]

use oxb_infra_feeds::{is_known, names, spawn};
use tokio::sync::mpsc;
use tokio::task::JoinSet;

const ALL: [&str; 8] = [
    "okx",
    "binance",
    "bybit",
    "kraken",
    "gate",
    "kucoin",
    "cryptocom",
    "htx",
];

#[test]
fn names_lists_the_eight_feeds_in_a_fixed_order() {
    assert_eq!(names(), ALL);
    assert!(ALL.iter().all(|n| is_known(n)));
    assert!(
        !is_known("replay"),
        "the replay driver is not a public feed"
    );
    assert!(!is_known("OKX"), "names are exact");
}

/// Each name starts one task; an unknown one starts none. The tasks are stopped at once (they
/// would reach the public endpoints; the driver suites cover the traffic on local servers).
#[tokio::test]
async fn spawn_starts_each_feed_and_refuses_unknown_names() {
    let (tx, _rx) = mpsc::channel(16);
    let mut tasks = JoinSet::new();
    for name in ALL {
        assert!(spawn(name, &["BTCUSDT"], tx.clone(), &mut tasks), "{name}");
    }
    assert_eq!(tasks.len(), ALL.len());
    assert!(!spawn("nope", &["BTCUSDT"], tx, &mut tasks));
    assert_eq!(
        tasks.len(),
        ALL.len(),
        "nothing started for an unknown name"
    );
    tasks.shutdown().await;
}
