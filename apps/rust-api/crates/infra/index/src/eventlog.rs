//! The `eventlog` driver: index ticks on the engines' event log (MKD-4, EXC-21), one subject per
//! symbol, `evt.index_<symbol>.0` (`evt.index_btcusdt.0`), each record one [`IndexTick`] as JSON
//! with its id as the message id, so a tick appended twice is stored once (EXC-26).
//!
//! Ticks are appended in grid order, so `at_ms` grows with the sequence and
//! [`IndexLog::first_at_or_after`] is a binary search over the sequence (about 20 reads for a
//! month of ticks). The breaker trips and resets of MKD-14 ([`BreakerEvent`], told apart by their
//! `breaker` field, id `index.<SYMBOL>.<atMs>.breaker`) share the subject; the tick reads skip
//! them (a few records per freeze, so the scan past them is short).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_infra_eventlog::{EventLog, EventLogError, Subject};

use crate::{BreakerEvent, IndexError, IndexLog, IndexRecord, IndexTick, Result, check_symbol};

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

    /// The record stored at `seq` (1..=last) of `subject`.
    async fn at_seq(&self, subject: &Subject, seq: u64) -> Result<IndexRecord> {
        let mut reader = self.log.read(subject, seq).await.map_err(backend)?;
        let record = reader
            .next()
            .await
            .ok_or_else(|| IndexError::Backend(format!("{subject}: no record {seq}")))?
            .map_err(backend)?;
        serde_json::from_slice(&record.payload).map_err(|e| IndexError::Codec(e.to_string()))
    }

    /// The first tick at `seq` or after, up to `last`, with its sequence (breaker records
    /// skipped).
    async fn tick_from(
        &self,
        subject: &Subject,
        seq: u64,
        last: u64,
    ) -> Result<Option<(u64, IndexTick)>> {
        for s in seq..=last {
            if let IndexRecord::Tick(t) = self.at_seq(subject, s).await? {
                return Ok(Some((s, t)));
            }
        }
        Ok(None)
    }

    /// The last tick at `seq` or before, with its sequence (breaker records skipped).
    async fn tick_back_from(
        &self,
        subject: &Subject,
        seq: u64,
    ) -> Result<Option<(u64, IndexTick)>> {
        for s in (1..=seq).rev() {
            if let IndexRecord::Tick(t) = self.at_seq(subject, s).await? {
                return Ok(Some((s, t)));
            }
        }
        Ok(None)
    }

    async fn append_record(&self, symbol: &str, id: &str, payload: &[u8]) -> Result<()> {
        let subject = subject(symbol)?;
        self.log
            .append(&subject, id, payload, None)
            .await
            .map_err(backend)?;
        Ok(())
    }
}

#[async_trait]
impl IndexLog for EventLogIndex {
    async fn append(&self, tick: &IndexTick) -> Result<()> {
        let payload = serde_json::to_vec(tick).map_err(|e| IndexError::Codec(e.to_string()))?;
        self.append_record(&tick.symbol, &tick.id, &payload).await
    }

    async fn append_breaker(&self, event: &BreakerEvent) -> Result<()> {
        let payload = serde_json::to_vec(event).map_err(|e| IndexError::Codec(e.to_string()))?;
        self.append_record(&event.symbol, &event.id, &payload).await
    }

    async fn first_at_or_after(&self, symbol: &str, at_ms: i64) -> Result<Option<IndexTick>> {
        let subject = subject(symbol)?;
        let last = self.log.last_seq(&subject).await.map_err(backend)?;
        let Some((last_tick, newest)) = self.tick_back_from(&subject, last).await? else {
            return Ok(None);
        };
        if newest.at_ms < at_ms {
            return Ok(None);
        }
        // Smallest seq in lo..=hi whose next tick (at it or after) is at or after `at_ms`; `hi`
        // always qualifies, and that predicate grows with the sequence.
        let (mut lo, mut hi, mut found) = (1u64, last_tick, newest);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let Some((_, tick)) = self.tick_from(&subject, mid, hi).await? else {
                return Err(IndexError::Backend(format!(
                    "{subject}: no tick in {mid}..={hi}"
                )));
            };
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
        let last = self.log.last_seq(&subject).await.map_err(backend)?;
        Ok(self.tick_back_from(&subject, last).await?.map(|(_, t)| t))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::Arc;

    use oxb_infra_eventlog::memory::MemoryEventLog;

    use super::*;
    use crate::contract;

    fn make() -> std::pin::Pin<Box<dyn std::future::Future<Output = Box<dyn IndexLog>> + Send>> {
        Box::pin(async {
            Box::new(EventLogIndex::new(Arc::new(MemoryEventLog::new()))) as Box<dyn IndexLog>
        })
    }

    #[tokio::test]
    async fn eventlog_contract() {
        contract::append_then_read(&make, "CTRAPPENDBTC").await;
        contract::append_is_idempotent(&make, "CTRIDEMBTC").await;
        contract::first_at_or_after_searches(&make, "CTRSEARCHBTC").await;
        contract::symbols_are_separate(&make, "CTRAAA", "CTRBBB").await;
    }

    #[test]
    fn subject_is_lowercase_per_symbol() {
        assert_eq!(
            subject("BTCUSDT").unwrap().to_string(),
            "evt.index_btcusdt.0"
        );
        assert!(subject("btc-usdt").is_err());
        assert!(subject("").is_err());
    }

    #[tokio::test]
    async fn stored_tick_json_is_the_event_shape() {
        let log = Arc::new(MemoryEventLog::new());
        let idx = EventLogIndex::new(log.clone());
        let t = contract::tick("BTCUSDT", 1250, "64000.1");
        idx.append(&t).await.unwrap();
        let s = subject("BTCUSDT").unwrap();
        let rec = log
            .read(&s, 1)
            .await
            .unwrap()
            .next()
            .await
            .unwrap()
            .unwrap();
        assert_eq!(rec.msg_id, "index.BTCUSDT.1250");
        let v: serde_json::Value = serde_json::from_slice(&rec.payload).unwrap();
        assert_eq!(v["atMs"], 1250);
        assert_eq!(v["price"], "64000.1");
        assert_eq!(v["sources"][0]["status"], "used");
    }
}
