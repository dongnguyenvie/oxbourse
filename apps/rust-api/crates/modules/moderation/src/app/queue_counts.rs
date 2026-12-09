//! `adminModerationQueueCounts` (MOD-92): the numbers of the admin home and the queue tabs.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::ReportStatus;

use super::UseCases;

/// A report count per status.
#[derive(Debug, Clone, PartialEq)]
pub struct StatusCount {
    pub status: String,
    pub count: i64,
}

/// The numbers of MOD-92.
#[derive(Debug, Clone, PartialEq)]
pub struct QueueCountsView {
    pub reports_by_status: Vec<StatusCount>,
    pub auto_hidden: i64,
    pub oldest_open_report_at: Option<DateTime<Utc>>,
    pub my_claims: i64,
    pub open_flags: i64,
    pub pending_appeals: i64,
}

impl UseCases {
    /// Counts the queues and the caller's live claims.
    pub async fn admin_moderation_queue_counts(
        &self,
        moderator_id: &str,
    ) -> Result<QueueCountsView, AppError> {
        let conn = self.db.conn();
        let reports = self.consumers.reports.counts(conn).await?;
        let pending_appeals = self.repo.pending_appeals(self.db.conn()).await?;
        let my_claims = self
            .repo
            .count_live_claims(self.db.conn(), moderator_id, self.clock.now())
            .await?;
        Ok(QueueCountsView {
            reports_by_status: ReportStatus::ALL
                .iter()
                .map(|s| StatusCount {
                    status: s.as_str().to_owned(),
                    count: reports
                        .reports_by_status
                        .get(s.as_str())
                        .copied()
                        .unwrap_or(0),
                })
                .collect(),
            auto_hidden: reports.auto_hidden,
            oldest_open_report_at: reports.oldest_open_report_at,
            my_claims,
            open_flags: reports.open_flags,
            pending_appeals,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;

    #[tokio::test]
    async fn admin_moderation_queue_counts_rules() {
        let Some(h) = Harness::with_db() else { return };
        let (a, b) = (h.staffer("a@example.test"), h.staffer("b@example.test"));
        let (reporter, target) = (h.user(), h.user());
        let r1 = h.report(&reporter, &target, "OPEN", 30);
        let r2 = h.report(&reporter, &target, "OPEN", 20);
        h.report(&reporter, &target, "IN_REVIEW", 10);
        h.report(&reporter, &target, "DISMISSED", 5);
        h.reports.hidden.lock().unwrap().insert(target.clone());
        *h.reports.open_flags.lock().unwrap() = 7;
        let before = h.cases.admin_moderation_queue_counts(&a).await.unwrap();
        // The appeal count reads the whole table, which other tests change: only a floor holds.
        let sus = h
            .act(
                &target,
                oxb_kernel_core::enums::ModerationActionType::Suspend,
                Some(3),
            )
            .await;
        h.appeal(&sus).await;
        h.cases
            .admin_claim_queue_item(&a, "REPORT", &r1.id)
            .await
            .unwrap();
        h.cases
            .admin_claim_queue_item(&a, "REPORT", &r2.id)
            .await
            .unwrap();
        let mine = h.cases.admin_moderation_queue_counts(&a).await.unwrap();
        let count = |v: &crate::app::QueueCountsView, s: &str| {
            v.reports_by_status
                .iter()
                .find(|c| c.status == s)
                .unwrap()
                .count
        };
        assert_eq!(count(&mine, "OPEN"), 2);
        assert_eq!(count(&mine, "IN_REVIEW"), 1);
        assert_eq!(count(&mine, "DISMISSED"), 1);
        assert_eq!(count(&mine, "ACTIONED"), 0);
        assert_eq!(mine.auto_hidden, 1);
        assert_eq!(mine.open_flags, 7);
        assert_eq!(mine.oldest_open_report_at, Some(r1.created_at));
        assert_eq!(mine.my_claims, 2);
        assert!(mine.pending_appeals >= 1);
        assert_eq!(before.my_claims, 0);
        // Another moderator holds none; a claim that ran out no longer counts.
        assert_eq!(
            h.cases
                .admin_moderation_queue_counts(&b)
                .await
                .unwrap()
                .my_claims,
            0
        );
        h.clock.advance(chrono::Duration::minutes(31));
        assert_eq!(
            h.cases
                .admin_moderation_queue_counts(&a)
                .await
                .unwrap()
                .my_claims,
            0
        );
    }
}
