//! The `replay` source of the `marketdata` service (`MARKET_FEED=replay`, MKD-1, MKD-6, OSS-10):
//! the recorded ticks of `MARKET_REPLAY_FILE` play instead of the exchange feeds, so the demo
//! runs offline. Each tick is stamped with the wall clock when it is sent (the recording's own
//! time is long past the staleness window, MKD-2), the order and gaps are the file's.

use std::time::{SystemTime, UNIX_EPOCH};

use oxb_infra_feeds::replay::{Pace, ReplayFeed};
use oxb_infra_feeds::{PriceFeed, Tick};
use oxb_kernel_config::Market;
use tokio::sync::mpsc;
use tokio::task::JoinSet;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

/// Loads the replay file of `market` and starts its task on `tasks`, sending into `out`. An
/// unset or unreadable file is an error (the service refuses to start, like an unknown feed).
pub(super) fn spawn_replay(
    market: &Market,
    out: mpsc::Sender<Tick>,
    tasks: &mut JoinSet<()>,
) -> Result<(), String> {
    if market.replay_file.is_empty() {
        return Err("MARKET_FEED=replay needs MARKET_REPLAY_FILE".into());
    }
    let pace = match market.replay_speed {
        0 => Pace::Instant,
        n => Pace::Recorded(n),
    };
    let feed = ReplayFeed::from_file(&market.replay_file, pace).map_err(|e| e.to_string())?;
    tasks.spawn(play(feed, market.replay_loop, out));
    Ok(())
}

async fn play(mut feed: impl PriceFeed, repeat: bool, out: mpsc::Sender<Tick>) {
    loop {
        if let Err(e) = feed.connect().await {
            tracing::error!(error = %e, "market-data: replay feed stopped");
            return;
        }
        let mut sent = 0_u64;
        loop {
            match feed.next_tick().await {
                Ok(Some(mut tick)) => {
                    tick.ts_ms = now_ms();
                    sent += 1;
                    if out.send(tick).await.is_err() {
                        return;
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    tracing::error!(error = %e, "market-data: replay feed stopped");
                    return;
                }
            }
        }
        // A file without ticks or a never-paced loop must not spin.
        if !repeat || sent == 0 {
            return;
        }
        tokio::task::yield_now().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &str = include_str!("../../../../infra/feeds/fixtures/btcusdt.jsonl");

    #[tokio::test]
    async fn replay_stamps_ticks_now_and_loops() {
        let feed = ReplayFeed::from_jsonl(FIXTURE, Pace::Instant).unwrap();
        let (tx, mut rx) = mpsc::channel(1_024);
        let before = now_ms();
        let task = tokio::spawn(play(feed, true, tx));
        let per_pass = FIXTURE.lines().filter(|l| !l.trim().is_empty()).count();
        for _ in 0..per_pass * 2 {
            let t = rx.recv().await.unwrap();
            assert!(t.ts_ms >= before, "stamped with the wall clock");
        }
        drop(rx);
        task.await.unwrap();
    }

    #[tokio::test]
    async fn replay_without_loop_ends() {
        let feed = ReplayFeed::from_jsonl(FIXTURE, Pace::Instant).unwrap();
        let (tx, mut rx) = mpsc::channel(1_024);
        play(feed, false, tx).await;
        let mut n = 0;
        while rx.recv().await.is_some() {
            n += 1;
        }
        assert_eq!(n, FIXTURE.lines().filter(|l| !l.trim().is_empty()).count());
    }

    #[test]
    fn replay_needs_its_file() {
        let (tx, _rx) = mpsc::channel(1);
        let market = Market {
            index_feeds: vec![],
            index_symbols: vec!["BTCUSDT".into()],
            index_stale_ms: 3_000,
            index_outlier_bps: 100,
            index_weights: Default::default(),
            index_quorum: 1,
            index_max_jump_bps: 500,
            index_breaker_reset_ms: 60_000,
            index_max_skew_ms: 5_000,
            feed: oxb_kernel_config::MarketFeed::Replay,
            replay_file: String::new(),
            replay_speed: 0,
            replay_loop: false,
        };
        assert!(spawn_replay(&market, tx, &mut JoinSet::new()).is_err());
    }
}
