//! The run of `notifications.purge-stale-tokens`, daily (NTF-10): drops the tokens not seen for 90
//! days.

use chrono::TimeDelta;
use oxb_infra_queue::JobResult;

use super::{UseCases, retry};
use crate::domain::constants::TOKEN_STALE_DAYS;

impl UseCases {
    pub async fn run_purge_stale_tokens(&self) -> JobResult {
        let before = self.clock.now() - TimeDelta::days(TOKEN_STALE_DAYS);
        let n = self
            .repo
            .delete_stale_tokens(self.db.conn(), before)
            .await
            .map_err(retry)?;
        if n > 0 {
            tracing::info!(count = n, "notifications: stale push tokens purged");
        }
        Ok(())
    }
}
