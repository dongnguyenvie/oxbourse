//! `adminClaimQueueItem` (MOD-12): takes or refreshes the caller's claim for another 30 minutes.

use chrono::Duration;
use oxb_kernel_core::{AppError, codes};

use super::claims::claimed;
use super::reports::is_open;
use super::{Claim, UseCases};
use crate::domain::CLAIM_TTL;

impl UseCases {
    /// The claim; `CLAIMED` when someone else holds a live one.
    pub async fn admin_claim_queue_item(
        &self,
        moderator_id: &str,
        item_type: &str,
        item_id: &str,
    ) -> Result<Claim, AppError> {
        // The open state of the item: reports are safety's.
        let report = self
            .consumers
            .reports
            .report(self.db.conn(), item_id)
            .await?
            .ok_or_else(|| AppError::not_found(""))?;
        if !is_open(&report.status) {
            return Err(AppError::conflict(codes::ALREADY_RESOLVED, ""));
        }
        let now = self.clock.now();
        let ttl = Duration::from_std(CLAIM_TTL).unwrap_or_else(|_| Duration::minutes(30));
        let taken = self
            .repo
            .take_claim(
                self.db.conn(),
                item_type,
                item_id,
                moderator_id,
                now + ttl,
                now,
            )
            .await?;
        let mut claims = self
            .claims_for(self.db.conn(), item_type, &[item_id.to_owned()])
            .await?;
        match (taken, claims.remove(item_id)) {
            (true, Some(c)) => Ok(c),
            (_, held) => Err(claimed(held.as_ref().map_or("", |c| &c.moderator_name))),
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn admin_claim_queue_item_rules() {
        let Some(h) = Harness::with_db() else { return };
        let (a, b) = (h.staffer("a@example.test"), h.staffer("b@example.test"));
        let (reporter, target) = (h.user(), h.user());
        let report = h.report(&reporter, &target, "OPEN", 5);
        let claim = h
            .cases
            .admin_claim_queue_item(&a, "REPORT", &report.id)
            .await
            .unwrap();
        assert_eq!(claim.moderator_id, a);
        assert_eq!(claim.moderator_name, "a@example.test");
        assert_eq!(claim.expires_at - claim.claimed_at, Duration::minutes(30));
        // The own claim is refreshed.
        h.clock.advance(Duration::minutes(10));
        let again = h
            .cases
            .admin_claim_queue_item(&a, "REPORT", &report.id)
            .await
            .unwrap();
        assert_eq!(again.expires_at, h.clock.now() + Duration::minutes(30));
        assert_eq!(h.claim_rows(&report.id).await, 1);
        // Another moderator meets CLAIMED with the holder's email.
        let err = h
            .cases
            .admin_claim_queue_item(&b, "REPORT", &report.id)
            .await
            .unwrap_err();
        assert_eq!(err.code(), "CLAIMED");
        assert!(err.message().contains("a@example.test"));
        // After the claim ran out, another moderator takes it.
        h.clock.advance(Duration::minutes(31));
        let taken = h
            .cases
            .admin_claim_queue_item(&b, "REPORT", &report.id)
            .await
            .unwrap();
        assert_eq!(taken.moderator_id, b);
        // An unknown item is 404, a closed report is ALREADY_RESOLVED.
        let err = h
            .cases
            .admin_claim_queue_item(&a, "REPORT", &crate::app::testing::new_id())
            .await
            .unwrap_err();
        assert_eq!(err.status(), 404);
        let closed = h.report(&reporter, &target, "RESOLVED", 5);
        let err = h
            .cases
            .admin_claim_queue_item(&a, "REPORT", &closed.id)
            .await
            .unwrap_err();
        assert_eq!(err.code(), "ALREADY_RESOLVED");
    }
}
