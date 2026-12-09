//! `oxb_mod_binary` → market data: the index ticks the round scheduler prices rounds on (BIN-3,
//! BIN-20). The ticks are read from the index log (`oxb_infra_index`, MKD-4) on the engines' event
//! log of [`Deps::eventlog`](oxb_kernel_platform::Deps), the log the `marketdata` service appends
//! to: the same in-process log in single mode, JetStream in a cluster.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, TimeZone, Utc};
use oxb_infra_index::eventlog::EventLogIndex;
use oxb_infra_index::{IndexLog, normalize_symbol};
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_binary::{IndexTick, IndexTicks};

/// The index log as the binary module's [`IndexTicks`].
pub struct IndexLogTicks {
    log: Arc<dyn IndexLog>,
}

impl IndexLogTicks {
    /// Over any index log.
    pub fn new(log: Arc<dyn IndexLog>) -> Self {
        Self { log }
    }

    /// Over the index log kept on the process's event log.
    pub fn from_deps(deps: &Deps) -> Self {
        Self::new(Arc::new(EventLogIndex::new(deps.eventlog.clone())))
    }
}

#[async_trait]
impl IndexTicks for IndexLogTicks {
    async fn first_at_or_after(
        &self,
        index_symbol: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<IndexTick>, AppError> {
        let tick = self
            .log
            .first_at_or_after(&normalize_symbol(index_symbol), at.timestamp_millis())
            .await
            .map_err(AppError::internal)?;
        Ok(tick.and_then(|t| {
            let at = Utc.timestamp_millis_opt(t.at_ms).single()?;
            Some(IndexTick {
                id: t.id,
                at,
                price: t.price,
            })
        }))
    }
}
