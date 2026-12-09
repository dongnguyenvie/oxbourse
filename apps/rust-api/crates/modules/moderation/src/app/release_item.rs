//! `adminReleaseQueueItem` (MOD-12): lets go of the caller's own claim.

use oxb_kernel_core::AppError;

use super::UseCases;

impl UseCases {
    /// Drops the claim; someone else's claim is left alone.
    pub async fn admin_release_queue_item(
        &self,
        moderator_id: &str,
        item_type: &str,
        item_id: &str,
    ) -> Result<(), AppError> {
        Ok(self
            .repo
            .release_claim(self.db.conn(), item_type, item_id, moderator_id)
            .await?)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;

    #[tokio::test]
    async fn admin_release_queue_item_rules() {
        let Some(h) = Harness::with_db() else { return };
        let (a, b) = (h.staffer("a@example.test"), h.staffer("b@example.test"));
        let (reporter, target) = (h.user(), h.user());
        let report = h.report(&reporter, &target, "OPEN", 5);
        h.cases
            .admin_claim_queue_item(&a, "REPORT", &report.id)
            .await
            .unwrap();
        // Another moderator's release leaves the claim.
        h.cases
            .admin_release_queue_item(&b, "REPORT", &report.id)
            .await
            .unwrap();
        assert_eq!(h.claim_rows(&report.id).await, 1);
        // The own release drops it, and a second one is harmless.
        h.cases
            .admin_release_queue_item(&a, "REPORT", &report.id)
            .await
            .unwrap();
        assert_eq!(h.claim_rows(&report.id).await, 0);
        h.cases
            .admin_release_queue_item(&a, "REPORT", &report.id)
            .await
            .unwrap();
    }
}
