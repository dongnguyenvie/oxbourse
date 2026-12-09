//! The feeds compiled into this crate, by name: the one place an app or a config reaches a source
//! (MKD-1). Nothing outside this crate spells a source.

use tokio::sync::mpsc;
use tokio::task::JoinSet;

use crate::{BACKOFF_BASE, BACKOFF_MAX, Backoff, HEARTBEAT_TIMEOUT, PriceFeed, Tick, run};

/// The names of the public trade feeds compiled in, in a fixed order.
pub fn names() -> Vec<&'static str> {
    [
        #[cfg(feature = "okx")]
        "okx",
        #[cfg(feature = "binance")]
        "binance",
        #[cfg(feature = "bybit")]
        "bybit",
        #[cfg(feature = "kraken")]
        "kraken",
        #[cfg(feature = "gate")]
        "gate",
        #[cfg(feature = "cryptocom")]
        "cryptocom",
        #[cfg(feature = "htx")]
        "htx",
        #[cfg(feature = "kucoin")]
        "kucoin",
        #[cfg(feature = "kucoin")]
        "kucoin",
        #[cfg(feature = "cryptocom")]
        "cryptocom",
        #[cfg(feature = "htx")]
        "htx",
    ]
    .to_vec()
}

/// True when `name` is a feed compiled in.
pub fn is_known(name: &str) -> bool {
    names().contains(&name)
}

/// Starts the feed `name` on `tasks`, subscribed to `symbols` (such as `BTCUSDT`), sending its
/// ticks to `out`: it reconnects with backoff when its connection fails ([`run`]) and stops when
/// `out` closes or its input is unusable. Returns false, starting nothing, for a name that is not
/// compiled in ([`is_known`]).
#[allow(unused_variables, unreachable_code)]
pub fn spawn(
    name: &str,
    symbols: &[&str],
    out: mpsc::Sender<Tick>,
    tasks: &mut JoinSet<()>,
) -> bool {
    match name {
        #[cfg(feature = "okx")]
        "okx" => {
            tasks.spawn(drive(crate::okx::OkxFeed::new(symbols), out));
        }
        #[cfg(feature = "binance")]
        "binance" => {
            tasks.spawn(drive(crate::binance::BinanceFeed::new(symbols), out));
        }
        #[cfg(feature = "bybit")]
        "bybit" => {
            tasks.spawn(drive(crate::bybit::BybitFeed::new(symbols), out));
        }
        #[cfg(feature = "kraken")]
        "kraken" => {
            tasks.spawn(drive(crate::kraken::KrakenFeed::new(symbols), out));
        #[cfg(feature = "gate")]
        "gate" => {
            tasks.spawn(drive(crate::gate::GateFeed::new(symbols), out));
        #[cfg(feature = "cryptocom")]
        "cryptocom" => {
            tasks.spawn(drive(crate::cryptocom::CryptocomFeed::new(symbols), out));
        #[cfg(feature = "htx")]
        "htx" => {
            tasks.spawn(drive(crate::htx::HtxFeed::new(symbols), out));
        #[cfg(feature = "kucoin")]
        "kucoin" => {
            tasks.spawn(drive(crate::kucoin::KucoinFeed::new(symbols), out));
        }
        #[cfg(feature = "gate")]
        "gate" => {
            tasks.spawn(drive(crate::gate::GateFeed::new(symbols), out));
        }
        #[cfg(feature = "kucoin")]
        "kucoin" => {
            tasks.spawn(drive(crate::kucoin::KucoinFeed::new(symbols), out));
        }
        #[cfg(feature = "cryptocom")]
        "cryptocom" => {
            tasks.spawn(drive(crate::cryptocom::CryptocomFeed::new(symbols), out));
        }
        #[cfg(feature = "htx")]
        "htx" => {
            tasks.spawn(drive(crate::htx::HtxFeed::new(symbols), out));
        }
        _ => return false,
    }
    true
}

/// One feed until it ends or the receiver is gone; a connection failure is retried inside
/// [`run`], a bad input stops the feed.
#[allow(dead_code)]
async fn drive<F: PriceFeed>(mut feed: F, out: mpsc::Sender<Tick>) {
    let mut backoff = Backoff::new(BACKOFF_BASE, BACKOFF_MAX);
    if let Err(e) = run(&mut feed, &out, HEARTBEAT_TIMEOUT, &mut backoff).await {
        tracing::error!(source = feed.source(), error = %e, "feed stopped");
    }
}
