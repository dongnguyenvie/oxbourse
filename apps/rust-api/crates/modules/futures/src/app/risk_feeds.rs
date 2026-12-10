//! The risk service's published figures (RSK-8, RSK-32) read back from the mark and funding logs
//! on the event log, as the module's [`Feeds`].

use crate::domain::errors;
use std::sync::Arc;

use super::{Feeds, FundingRateRow};
use async_trait::async_trait;
use oxb_infra_eventlog::EventLog;
use oxb_kernel_core::AppError;

use super::funding_feed::{FundingLog, SkipReason};
use super::mark_feed::MarkLog;

/// The mark and funding logs as the futures module's [`Feeds`].
pub struct LogFeeds {
    marks: MarkLog,
    funding: FundingLog,
}

impl LogFeeds {
    /// The logs on the engines' event log `log`.
    #[must_use]
    pub fn new(log: &Arc<dyn EventLog>) -> Self {
        Self {
            marks: MarkLog::new(Arc::clone(log)),
            funding: FundingLog::new(Arc::clone(log)),
        }
    }
}

#[async_trait]
impl Feeds for LogFeeds {
    async fn mark(&self, symbol: &str) -> Result<Option<u64>, AppError> {
        Ok(self
            .marks
            .latest(symbol)
            .await
            .map_err(errors::engine_unavailable)?
            .map(|t| t.mark_price))
    }

    async fn funding(&self, symbol: &str, first: usize) -> Result<Vec<FundingRateRow>, AppError> {
        let events = self
            .funding
            .history(symbol, first)
            .await
            .map_err(errors::engine_unavailable)?;
        Ok(events
            .into_iter()
            .map(|e| FundingRateRow {
                funding_time: e.funding_time,
                rate: e.rate,
                mark_ticks: e.mark_price,
                skipped: e.skipped.map(|s| {
                    match s {
                        SkipReason::NoMark => "noMark",
                        SkipReason::NoSamples => "noSamples",
                        SkipReason::Late => "late",
                    }
                    .to_owned()
                }),
            })
            .collect())
    }
}
