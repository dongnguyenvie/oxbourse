//! `oxb_mod_futures` reads the risk service's published figures (RSK-8, RSK-32) from the mark and
//! funding logs on the event log (ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_platform::Deps;
use oxb_mod_futures::app::{Feeds, FundingRateRow};

use crate::funding::{FundingLog, SkipReason};
use crate::mark::MarkLog;

/// The mark and funding logs as the futures module's [`Feeds`].
pub struct FuturesFeeds {
    marks: MarkLog,
    funding: FundingLog,
}

impl FuturesFeeds {
    /// The logs on the process's event log.
    pub fn new(deps: &Deps) -> Self {
        Self {
            marks: MarkLog::new(Arc::clone(&deps.eventlog)),
            funding: FundingLog::new(Arc::clone(&deps.eventlog)),
        }
    }
}

/// A failure of the event log: 503 `ENGINE_UNAVAILABLE`.
fn down(e: impl std::fmt::Display) -> AppError {
    AppError::new(
        503,
        codes::ENGINE_UNAVAILABLE,
        "the risk service's logs are not reachable; try again",
    )
    .wrap(e.to_string())
}

#[async_trait]
impl Feeds for FuturesFeeds {
    async fn mark(&self, symbol: &str) -> Result<Option<u64>, AppError> {
        Ok(self
            .marks
            .latest(symbol)
            .await
            .map_err(down)?
            .map(|t| t.mark_price))
    }

    async fn funding(&self, symbol: &str, first: usize) -> Result<Vec<FundingRateRow>, AppError> {
        let events = self.funding.history(symbol, first).await.map_err(down)?;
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
                    }
                    .to_owned()
                }),
            })
            .collect())
    }
}
