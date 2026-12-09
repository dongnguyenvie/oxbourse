//! The `eventlog` driver: index ticks on the engines' event log (MKD-4, EXC-21), one subject per
//! symbol, `evt.index_<symbol>.0` (`evt.index_btcusdt.0`), each record one [`IndexTick`] as JSON
//! with its id as the message id, so a tick appended twice is stored once (EXC-26).
//!
//! Ticks are appended in grid order, so `at_ms` grows with the sequence and
//! [`IndexLog::first_at_or_after`] is a binary search over the sequence (about 20 reads for a
//! month of ticks).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_infra_eventlog::{EventLog, EventLogError, Subject};

use crate::{IndexError, IndexLog, IndexTick, Result, check_symbol};

/// The engine name of the index log.
pub const ENGINE_PREFIX: &str = "index_";

/// The event log subject of `symbol`'s index ticks.
///
/// # Errors
/// [`IndexError::InvalidSymbol`] for a symbol outside `A-Z0-9`.
pub fn subject(symbol: &str) -> Result<Subject> {
    check_symbol(symbol)?;
    let engine = format!("{ENGINE_PREFIX}{}", symbol.to_ascii_lowercase());
    Subject::evt(&engine, 0).map_err(|_| IndexError::InvalidSymbol(symbol.to_owned()))
}

fn backend(e: EventLogError) -> IndexError {
    IndexError::Backend(e.to_string())
}

/// Index ticks kept on an [`EventLog`] (its `memory` driver in single mode, `jetstream` in
/// cluster mode).
#[derive(Clone)]
pub struct EventLogIndex {
    log: Arc<dyn EventLog>,
}

impl EventLogIndex {
    /// The index log over `log`.
    #[must_use]
    pub fn new(log: Arc<dyn EventLog>) -> Self {
        Self { log }
    }

    /// The tick stored at `seq` (1..=last) of `subject`.
    async fn at_seq(&self, subject: &Subject, seq: u64) -> Result<IndexTick> {
        let mut reader = self.log.read(subject, seq).await.map_err(backend)?;
        let record = reader
            .next()
            .await
            .ok_or_else(|| IndexError::Backend(format!("{subject}: no record {seq}")))?
            .map_err(backend)?;
        serde_json::from_slice(&record.payload).map_err(|e| IndexError::Codec(e.to_string()))
    }
}

#[async_trait]
impl IndexLog for EventLogIndex {
    async fn append(&self, tick: &IndexTick) -> Result<()> {
        let subject = subject(&tick.symbol)?;
        let payload = serde_json::to_vec(tick).map_err(|e| IndexError::Codec(e.to_string()))?;
        self.log
            .append(&subject, &tick.id, &payload, None)
            .await
            .map_err(backend)?;
        Ok(())
    }

    async fn first_at_or_after(&self, symbol: &str, at_ms: i64) -> Result<Option<IndexTick>> {
        let subject = subject(symbol)?;
        let last = self.log.last_seq(&subject).await.map_err(backend)?;
        if last == 0 {
            return Ok(None);
        }
        let newest = self.at_seq(&subject, last).await?;
        if newest.at_ms < at_ms {
            return Ok(None);
        }
        // Smallest seq in lo..=hi whose tick is at or after `at_ms`; `hi` always qualifies.
        let (mut lo, mut hi, mut found) = (1u64, last, newest);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let tick = self.at_seq(&subject, mid).await?;
            if tick.at_ms >= at_ms {
                hi = mid;
                found = tick;
            } else {
                lo = mid + 1;
            }
        }
        Ok(Some(found))
    }

    async fn latest(&self, symbol: &str) -> Result<Option<IndexTick>> {
        let subject = subject(symbol)?;
        match self.log.last_seq(&subject).await.map_err(backend)? {
            0 => Ok(None),
            last => self.at_seq(&subject, last).await.map(Some),
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-4.9: eventlog passes the shared contract suite on the memory log"]
    fn eventlog_contract() {}
}
