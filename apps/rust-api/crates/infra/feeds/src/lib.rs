//! `oxb_infra_feeds`: external price feeds behind one trait (MKD-1, ENG-587).
//!
//! A [`PriceFeed`] is one source of public trade ticks (no API keys). [`run`] drives a feed:
//! it connects, forwards ticks to a bounded channel, and reconnects after a failure or a silent
//! connection (heartbeat) with exponential backoff and jitter capped at 30 s ([`Backoff`]). The
//! `replay` driver plays recorded ticks from a file for tests and the offline demo; exchange
//! drivers live in their own features and are the only place a source is named.
#![deny(missing_docs)]

use std::time::Duration;

use async_trait::async_trait;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;

#[cfg(feature = "binance")]
pub mod binance;
#[cfg(feature = "bybit")]
pub mod bybit;
#[cfg(feature = "contract")]
pub mod contract;
#[cfg(feature = "okx")]
pub mod okx;
#[cfg(feature = "replay")]
pub mod replay;

/// Longest wait between two connection attempts (MKD-1).
pub const BACKOFF_MAX: Duration = Duration::from_secs(30);
/// First wait between two connection attempts.
pub const BACKOFF_BASE: Duration = Duration::from_millis(500);
/// A connection that delivers nothing for this long counts as dead and is reconnected.
pub const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(10);

/// Feed failure.
#[derive(Debug, thiserror::Error)]
pub enum FeedError {
    /// The connection could not be opened or was lost; the feed is reconnected.
    #[error("feeds: connection: {0}")]
    Connection(String),
    /// A message could not be decoded.
    #[error("feeds: protocol: {0}")]
    Protocol(String),
    /// The input of a driver is unusable (replay file missing or malformed); not retried.
    #[error("feeds: input: {0}")]
    Input(String),
}

/// Result of the feed operations.
pub type Result<T> = std::result::Result<T, FeedError>;

/// One last-trade price of a symbol at a source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tick {
    /// Source name (a feed adapter name, or `replay` data's own).
    pub source: String,
    /// Exchange-neutral symbol, such as `BTCUSDT`.
    pub symbol: String,
    /// Last trade price.
    #[serde(with = "rust_decimal::serde::str")]
    pub price: Decimal,
    /// Source timestamp, milliseconds since the Unix epoch.
    pub ts_ms: i64,
}

/// A source of ticks. Drivers only open the stream and read it; reconnect, heartbeat and backoff
/// are the job of [`run`].
// async_trait on a `Result`-returning trait trips this lint (false positive).
#[allow(clippy::double_must_use)]
#[async_trait]
pub trait PriceFeed: Send {
    /// Name of the source, used in logs and metrics.
    fn source(&self) -> &str;

    /// Opens (or reopens) the stream and subscribes the symbols.
    async fn connect(&mut self) -> Result<()>;

    /// The next tick; `Ok(None)` when the stream ended for good (replay reached its end), which
    /// stops [`run`] without a reconnect.
    async fn next_tick(&mut self) -> Result<Option<Tick>>;
}

/// Exponential backoff with jitter, capped at [`BACKOFF_MAX`].
#[derive(Debug, Clone)]
pub struct Backoff {
    base: Duration,
    max: Duration,
    attempt: u32,
    seed: u64,
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new(BACKOFF_BASE, BACKOFF_MAX)
    }
}

impl Backoff {
    /// A backoff doubling from `base` up to `max`.
    pub fn new(base: Duration, max: Duration) -> Self {
        Self {
            base,
            max,
            attempt: 0,
            seed: 0x9E37_79B9_7F4A_7C15,
        }
    }

    /// Seeds the jitter (a fixed seed gives a fixed sequence).
    pub fn with_seed(mut self, seed: u64) -> Self {
        self.seed = seed | 1;
        self
    }

    /// Forgets the failures after a healthy connection.
    pub fn reset(&mut self) {
        self.attempt = 0;
    }

    /// The wait before the next attempt: `base * 2^attempt` capped at `max`, then a random 50..100 %
    /// of it; never above `max`.
    pub fn next_delay(&mut self) -> Duration {
        let exp = self
            .base
            .saturating_mul(1u32.checked_shl(self.attempt).unwrap_or(u32::MAX));
        let capped = exp.min(self.max);
        self.attempt = self.attempt.saturating_add(1);
        // xorshift64: jitter needs spread, not cryptographic strength.
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        let unit = (self.seed >> 11) as f64 / (1u64 << 53) as f64;
        capped.mul_f64(0.5 + unit * 0.5)
    }
}

/// Drives `feed` until it ends or `out` is closed: forwards each tick to `out`, and on a
/// connection failure or a silence longer than `heartbeat` waits [`Backoff::next_delay`] and
/// reconnects. A [`FeedError::Input`] stops the run and is returned. A tick that arrives
/// resets the backoff.
pub async fn run<F: PriceFeed>(
    feed: &mut F,
    out: &mpsc::Sender<Tick>,
    heartbeat: Duration,
    backoff: &mut Backoff,
) -> Result<()> {
    loop {
        let failure = match feed.connect().await {
            Err(e) => e,
            Ok(()) => loop {
                match tokio::time::timeout(heartbeat, feed.next_tick()).await {
                    Ok(Ok(Some(tick))) => {
                        backoff.reset();
                        if out.send(tick).await.is_err() {
                            return Ok(());
                        }
                    }
                    Ok(Ok(None)) => return Ok(()),
                    Ok(Err(e)) => break e,
                    Err(_) => break FeedError::Connection("heartbeat timeout".into()),
                }
            },
        };
        if matches!(failure, FeedError::Input(_)) {
            return Err(failure);
        }
        let delay = backoff.next_delay();
        tracing::warn!(source = feed.source(), error = %failure, ?delay, "feed down, reconnecting");
        tokio::time::sleep(delay).await;
    }
}
