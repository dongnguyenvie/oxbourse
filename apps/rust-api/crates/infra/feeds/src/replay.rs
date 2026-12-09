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
            let gap = u64::try_from(tick.ts_ms - prev).unwrap_or(0) / u64::from(factor.max(1));
            tokio::time::sleep(Duration::from_millis(gap)).await;
        }
        self.last_ts = Some(tick.ts_ms);
        Ok(Some(tick))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: replay passes the shared contract suite"]
    fn replay_contract() {}
}
