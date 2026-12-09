//! `subscriptions.reconcile` (SUB-14): every 6 hours every live transaction is refreshed from its
//! store, so a missed notification is caught up.

use oxb_infra_queue::{JobError, JobResult};
use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::constants::RECONCILE_PAGE;

impl UseCases {
    /// The job handler.
    pub async fn run_reconcile(&self) -> JobResult {
        self.reconcile()
            .await
            .map(|_| ())
            .map_err(|e| JobError::Retry(e.to_string()))
    }

    /// Refreshes every live transaction; returns how many were refreshed. A failure is logged and
    /// skipped.
    pub async fn reconcile(&self) -> Result<usize, AppError> {
        let mut count = 0;
        let mut after = String::new();
        loop {
            let page = self
                .repo
                .live_transactions(self.db.conn(), &after, RECONCILE_PAGE)
                .await?;
            for t in &page {
                if let Err(err) = self.refresh(t).await {
                    tracing::warn!(
                        store = %t.store,
                        transaction = %t.id,
                        err = %err,
                        "subscriptions: reconcile failed"
                    );
                    continue;
                }
                count += 1;
            }
            match page.last() {
                Some(last) if page.len() as i64 >= RECONCILE_PAGE => after = last.id.clone(),
                _ => return Ok(count),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::*;
    use crate::domain::constants::RECONCILE_PAGE;

    #[tokio::test]
    async fn reconcile_pages() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.user();
        let soon = h.now() + chrono::Duration::days(1);
        // ACTIVE, GRACE and ON_HOLD are live; EXPIRED and REVOKED are not.
        for (o, st) in [
            ("o1", "ACTIVE"),
            ("o2", "GRACE"),
            ("o3", "ON_HOLD"),
            ("o4", "EXPIRED"),
            ("o5", "REVOKED"),
        ] {
            h.seed(&u, "APP_STORE", o, st, soon);
        }
        // The store knows o1 and o3 (renewed, 30 days) and not o2: a failure is skipped.
        for o in ["o1", "o3", "o4"] {
            h.app
                .set_subscription(h.subscription(o, "bp_premium_1m", &u));
        }
        assert_eq!(h.cases.reconcile().await.unwrap(), 2);
        assert_eq!(
            h.repo.tx_of("APP_STORE", "o1").unwrap().expires_at,
            h.now() + chrono::Duration::days(30)
        );
        assert_eq!(h.repo.tx_of("APP_STORE", "o3").unwrap().status, "ACTIVE");
        // The expired one was not asked.
        assert_eq!(h.repo.tx_of("APP_STORE", "o4").unwrap().status, "EXPIRED");
        // The job handler succeeds even when every refresh fails.
        h.app.set_unavailable(true);
        assert!(h.cases.run_reconcile().await.is_ok());
        assert_eq!(h.cases.reconcile().await.unwrap(), 0);
    }

    #[tokio::test]
    async fn reconcile_pages_over_a_page() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.user();
        let soon = h.now() + chrono::Duration::days(1);
        let n = RECONCILE_PAGE as usize + 5;
        for i in 0..n {
            let o = format!("p{i}");
            h.seed(&u, "APP_STORE", &o, "ACTIVE", soon);
            h.app
                .set_subscription(h.subscription(&o, "bp_premium_1m", &u));
        }
        assert_eq!(h.cases.reconcile().await.unwrap(), n);
    }
}
