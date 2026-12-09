//! `moderation.sweep-claims`: deletes the expired claims (they are already free; this keeps the
//! table small).

use oxb_infra_queue::{JobError, JobResult};

use super::UseCases;

impl UseCases {
    /// The run of `sweep-claims`. Idempotent: a tick can run twice (ENG-486).
    pub async fn run_sweep_claims(&self) -> JobResult {
        self.repo
            .sweep_claims(self.db.conn(), self.clock.now())
            .await
            .map_err(|e| JobError::retry(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn run_sweep_claims_rules() {
        let Some(h) = Harness::with_db() else { return };
        // Ten years back, so the sweep reaches no claim of a test running at the same time.
        h.clock.advance(Duration::days(-3650));
        let a = h.staffer("a@example.test");
        let (reporter, target) = (h.user(), h.user());
        let old = h.report(&reporter, &target, "OPEN", 5);
        h.cases
            .admin_claim_queue_item(&a, "REPORT", &old.id)
            .await
            .unwrap();
        h.clock.advance(Duration::minutes(20));
        let live = h.report(&reporter, &target, "OPEN", 5);
        h.cases
            .admin_claim_queue_item(&a, "REPORT", &live.id)
            .await
            .unwrap();
        // The first claim ran out 10 minutes ago, the second has 30 left.
        h.clock.advance(Duration::minutes(15));
        h.cases.run_sweep_claims().await.unwrap();
        assert_eq!(h.claim_rows(&old.id).await, 0);
        assert_eq!(h.claim_rows(&live.id).await, 1);
        h.cases.run_sweep_claims().await.unwrap();
        assert_eq!(h.claim_rows(&live.id).await, 1);
    }
}
