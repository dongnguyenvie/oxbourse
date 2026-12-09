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
            tracing::info!(count = n, "stale push tokens purged");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, expo, tw};
    use chrono::{TimeDelta, TimeZone, Utc};
    use oxb_kernel_core::ids;

    #[tokio::test]
    async fn purge_stale_tokens_job() {
        let Some(h) = Harness::with_db() else { return };
        // a clock in 2020 keeps the delete to this test's own rows
        let today = Utc.with_ymd_and_hms(2020, 1, 1, 12, 0, 0).unwrap();
        h.set_now(today);
        let uid = ids::new_string();
        let (old, edge, fresh) = (expo(), expo(), expo());
        for (dev, tok, age) in [("d1", &old, 91), ("d2", &edge, 89), ("d3", &fresh, 1)] {
            h.cases
                .repo
                .upsert_token(
                    h.db.conn(),
                    &tw(&uid, dev, tok, today - TimeDelta::days(age)),
                )
                .await
                .unwrap();
        }
        h.cases.run_purge_stale_tokens().await.unwrap();
        let left: Vec<String> = h
            .cases
            .repo
            .active_tokens(h.db.conn(), &uid)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.token)
            .collect();
        assert_eq!(left.len(), 2);
        assert!(left.contains(&edge) && left.contains(&fresh) && !left.contains(&old));
        // idempotent
        h.cases.run_purge_stale_tokens().await.unwrap();
        assert_eq!(
            h.cases
                .repo
                .active_tokens(h.db.conn(), &uid)
                .await
                .unwrap()
                .len(),
            2
        );
    }
}
