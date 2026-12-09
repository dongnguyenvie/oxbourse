//! `oxb_mod_binary` → market data: the index ticks the round scheduler prices rounds on (BIN-3).
//!
//! The index aggregator (OXB-4.5, MKD-2..4) has no port yet, so [`NoIndexTicks`] answers that the
//! index log is empty: every round past its lock voids (BIN-14) until OXB-4.5 provides the ticks
//! and replaces it here.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_mod_binary::{IndexTick, IndexTicks};

/// No index log: no tick for any symbol.
pub struct NoIndexTicks;

#[async_trait]
impl IndexTicks for NoIndexTicks {
    async fn first_at_or_after(
        &self,
        _index_symbol: &str,
        _at: DateTime<Utc>,
    ) -> Result<Option<IndexTick>, AppError> {
        Ok(None)
    }
}
