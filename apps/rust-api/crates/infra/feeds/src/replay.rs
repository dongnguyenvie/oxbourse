//! The `replay` driver of `oxb_infra_feeds`: plays recorded ticks (one JSON [`Tick`] per line) in
//! order, for tests and the offline demo (MKD-1).

use std::collections::VecDeque;
use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;

use crate::{FeedError, PriceFeed, Result, Tick};

/// How fast a replay plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// Every tick at once (tests).
    Instant,
    /// The recorded gaps between ticks, divided by the factor (demo; 1 is real time).
    Recorded(u32),
}

/// Plays a recorded list of ticks once; `connect` rewinds to the start.
#[derive(Debug)]
pub struct ReplayFeed {
    ticks: Vec<Tick>,
    pending: VecDeque<Tick>,
    pace: Pace,
    last_ts: Option<i64>,
}

impl ReplayFeed {
    /// A replay of `jsonl`: one tick per line, blank lines ignored.
    pub fn from_jsonl(jsonl: &str, pace: Pace) -> Result<Self> {
        let ticks = jsonl
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty())
            .map(|(i, l)| {
                serde_json::from_str::<Tick>(l)
                    .map_err(|e| FeedError::Input(format!("line {}: {e}", i + 1)))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            pending: ticks.iter().cloned().collect(),
            ticks,
            pace,
            last_ts: None,
        })
    }

    /// A replay of the file at `path`.
    pub fn from_file(path: impl AsRef<Path>, pace: Pace) -> Result<Self> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path)
            .map_err(|e| FeedError::Input(format!("{}: {e}", path.display())))?;
        Self::from_jsonl(&text, pace)
    }
}

#[async_trait]
impl PriceFeed for ReplayFeed {
    fn source(&self) -> &str {
        "replay"
    }

    async fn connect(&mut self) -> Result<()> {
        self.pending = self.ticks.iter().cloned().collect();
        self.last_ts = None;
        Ok(())
    }

    async fn next_tick(&mut self) -> Result<Option<Tick>> {
        let Some(tick) = self.pending.pop_front() else {
            return Ok(None);
        };
        if let (Pace::Recorded(factor), Some(prev)) = (self.pace, self.last_ts) {
            let since = tick.ts_ms.checked_sub(prev).unwrap_or(0);
            let gap = u64::try_from(since).unwrap_or(0) / u64::from(factor.max(1));
            tokio::time::sleep(Duration::from_millis(gap)).await;
        }
        self.last_ts = Some(tick.ts_ms);
        Ok(Some(tick))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract;

    const FIXTURE: &str = include_str!("../fixtures/btcusdt.jsonl");

    fn expected() -> Vec<Tick> {
        FIXTURE
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[tokio::test]
    async fn replay_contract() {
        let mut feed = ReplayFeed::from_jsonl(FIXTURE, Pace::Instant).unwrap();
        contract::yields_ticks_in_order(&mut feed, &expected(), false).await;
        // `connect` rewinds: the same ticks again.
        contract::yields_ticks_in_order(&mut feed, &expected(), false).await;
        assert_eq!(feed.source(), "replay");
    }

    #[tokio::test]
    async fn blank_lines_are_ignored_and_bad_lines_name_their_number() {
        let text = format!("\n{}\n   \n", FIXTURE.lines().next().unwrap());
        let mut feed = ReplayFeed::from_jsonl(&text, Pace::Instant).unwrap();
        feed.connect().await.unwrap();
        assert!(feed.next_tick().await.unwrap().is_some());
        assert!(feed.next_tick().await.unwrap().is_none());
        assert!(feed.next_tick().await.unwrap().is_none(), "stays ended");
        let bad = format!("{}\nnot json\n", FIXTURE.lines().next().unwrap());
        let err = ReplayFeed::from_jsonl(&bad, Pace::Instant).unwrap_err();
        assert!(
            matches!(&err, FeedError::Input(m) if m.contains("line 2")),
            "{err}"
        );
        assert!(ReplayFeed::from_file("no/such/file.jsonl", Pace::Instant).is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn recorded_pace_sleeps_the_gaps_divided() {
        let mut feed = ReplayFeed::from_jsonl(FIXTURE, Pace::Recorded(10)).unwrap();
        feed.connect().await.unwrap();
        let start = tokio::time::Instant::now();
        let (got, end) = contract::drain(&mut feed, 100).await;
        assert_eq!(got.len(), 6);
        assert!(end.is_none());
        // 1000 -> 1290 is 290 ms of recorded time: 29 ms at 10x.
        assert_eq!(start.elapsed(), Duration::from_millis(29));
    }

    #[tokio::test]
    async fn run_ends_without_reconnecting_when_replay_ends() {
        let mut feed = ReplayFeed::from_jsonl(FIXTURE, Pace::Instant).unwrap();
        let (tx, mut rx) = tokio::sync::mpsc::channel(16);
        let mut b = crate::Backoff::default();
        crate::run(&mut feed, &tx, Duration::from_secs(1), &mut b)
            .await
            .unwrap();
        drop(tx);
        let mut n = 0;
        while rx.recv().await.is_some() {
            n += 1;
        }
        assert_eq!(n, 6);
    }
}
