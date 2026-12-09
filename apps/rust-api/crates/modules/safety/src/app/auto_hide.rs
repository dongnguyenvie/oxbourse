//! The auto-hide: SAF-16 (underage hides at once) and SAF-18 (3 distinct trusted reporters in 30
//! days). Low-trust reports trigger neither (SAF-36).

use chrono::Duration;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::{MemberStatus, ModerationPriority, ReportReason, UserFlagType};
use oxb_mod_safety_port::AutoHidden;
use serde_json::json;

use super::UseCases;
use crate::domain::Report;
use crate::domain::constants::{
    AUTO_HIDE_REPORTERS, AUTO_HIDE_REPORTS, AUTO_HIDE_UNDERAGE, AUTO_HIDE_WINDOW,
};

impl UseCases {
    /// Evaluates a filed report.
    pub(super) async fn auto_hide(&self, r: &Report, reason: ReportReason) -> Result<(), AppError> {
        if r.is_low_trust {
            return Ok(());
        }
        if reason == ReportReason::Underage {
            return self.hide(&r.reported_id, AUTO_HIDE_UNDERAGE).await;
        }
        let since = self.clock.now() - Duration::from_std(AUTO_HIDE_WINDOW).unwrap_or_default();
        let n = self
            .core
            .repo()
            .trusted_open_reporters(self.db.conn(), &r.reported_id, since)
            .await?;
        if n >= AUTO_HIDE_REPORTERS {
            return self.hide(&r.reported_id, AUTO_HIDE_REPORTS).await;
        }
        Ok(())
    }

    /// SAF-20 / SAF-23 / SAF-37: ACTIVE -> HIDDEN (a paused member stays paused; the open flag
    /// keeps them out of the member directory), an urgent AUTO_HIDDEN flag and every open report
    /// raised.
    async fn hide(&self, user_id: &str, reason: &str) -> Result<(), AppError> {
        let repo = self.core.repo();
        let mut tx = self.db.begin().await?;
        let already = repo
            .has_open_flag(tx.conn(), user_id, UserFlagType::AutoHidden.as_str())
            .await?;
        self.consumers
            .members
            .transition_status(
                tx.conn(),
                user_id,
                MemberStatus::Active.as_str(),
                MemberStatus::Hidden.as_str(),
            )
            .await?;
        repo.raise_open_reports_to_urgent(tx.conn(), user_id, self.clock.now())
            .await?;
        if already {
            tx.commit().await?;
            return Ok(());
        }
        self.core
            .raise_flag_in(
                &mut tx,
                user_id,
                UserFlagType::AutoHidden.as_str(),
                ModerationPriority::Urgent.as_str(),
                Some(json!({ "reason": reason })),
            )
            .await?;
        self.publish_auto_hidden(
            &mut tx,
            &AutoHidden {
                user_id: user_id.to_owned(),
                reason: reason.to_owned(),
            },
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::{ReportContext, ReportReason};

    use crate::app::ReportUserInput;
    use crate::app::testing::Harness;

    async fn report(h: &Harness, who: &str, target: &str, reason: ReportReason) {
        h.cases
            .report_user(
                who,
                ReportUserInput {
                    user_id: target.to_owned(),
                    reason,
                    details: String::new(),
                    context: ReportContext::Profile,
                    conversation_id: None,
                },
            )
            .await
            .unwrap();
    }

    fn status(h: &Harness, who: &str) -> String {
        h.members.status.lock().unwrap()[who].clone()
    }

    #[tokio::test]
    async fn auto_hide_rules() {
        let Some(h) = Harness::with_db() else { return };

        // underage hides at once, urgent flag and report, one event
        let (a, minor) = (h.member(), h.member());
        report(&h, &a, &minor, ReportReason::Underage).await;
        assert_eq!(status(&h, &minor), "HIDDEN");
        let flags = h.repo.flags_of(&minor, "AUTO_HIDDEN");
        assert_eq!(flags.len(), 1);
        assert_eq!(flags[0].priority, "URGENT");
        assert_eq!(flags[0].details.as_ref().unwrap()["reason"], "underage");
        assert_eq!(
            h.repo.reports.lock().unwrap().last().unwrap().priority,
            "URGENT"
        );
        let hidden: Vec<_> = h
            .events
            .0
            .lock()
            .unwrap()
            .iter()
            .filter(|e| e.0 == "safety.autoHidden")
            .cloned()
            .collect();
        assert_eq!(hidden.len(), 1);
        assert_eq!(hidden[0].1["userId"], minor);
        assert_eq!(hidden[0].1["reason"], "underage");
        // a second report on a hidden member makes no second flag or event
        let b = h.member();
        report(&h, &b, &minor, ReportReason::Underage).await;
        assert_eq!(h.repo.flags_of(&minor, "AUTO_HIDDEN").len(), 1);
        assert_eq!(
            h.events
                .topics()
                .iter()
                .filter(|t| *t == "safety.autoHidden")
                .count(),
            1
        );

        // three distinct trusted reporters hide, two do not
        let target = h.member();
        let (r1, r2, r3) = (h.member(), h.member(), h.member());
        report(&h, &r1, &target, ReportReason::SpamScam).await;
        report(&h, &r1, &target, ReportReason::FakeProfile).await; // the same reporter again
        report(&h, &r2, &target, ReportReason::SpamScam).await;
        assert_eq!(status(&h, &target), "ACTIVE");
        assert!(h.repo.flags_of(&target, "AUTO_HIDDEN").is_empty());
        report(&h, &r3, &target, ReportReason::SpamScam).await;
        assert_eq!(status(&h, &target), "HIDDEN");
        let flag = &h.repo.flags_of(&target, "AUTO_HIDDEN")[0];
        assert_eq!(flag.details.as_ref().unwrap()["reason"], "reports");
        assert!(
            h.repo
                .reports
                .lock()
                .unwrap()
                .iter()
                .filter(|r| r.reported_id == target)
                .all(|r| r.priority == "URGENT")
        );
        // the flag and its event went out with it
        let topics = h.events.topics();
        assert!(topics.contains(&"safety.flagged".to_owned()));
        assert_eq!(h.repo.auto_hidden_ids_now(), 2);
    }

    #[tokio::test]
    async fn auto_hide_ignores_low_trust_and_old_reports() {
        let Some(h) = Harness::with_db() else { return };
        // a low-trust reporter's underage report hides nobody
        let banned = h.member();
        h.members
            .status
            .lock()
            .unwrap()
            .insert(banned.clone(), "BANNED".into());
        let minor = h.member();
        report(&h, &banned, &minor, ReportReason::Underage).await;
        assert_eq!(status(&h, &minor), "ACTIVE");
        assert!(h.repo.flags_of(&minor, "AUTO_HIDDEN").is_empty());

        // low-trust reports do not count to three
        let target = h.member();
        let (r1, r2) = (h.member(), h.member());
        report(&h, &r1, &target, ReportReason::SpamScam).await;
        report(&h, &r2, &target, ReportReason::SpamScam).await;
        report(&h, &banned, &target, ReportReason::SpamScam).await;
        assert_eq!(status(&h, &target), "ACTIVE");

        // reports older than 30 days do not count either
        let old = h.member();
        let (o1, o2, o3) = (h.member(), h.member(), h.member());
        report(&h, &o1, &old, ReportReason::SpamScam).await;
        report(&h, &o2, &old, ReportReason::SpamScam).await;
        h.clock.advance_days(31);
        report(&h, &o3, &old, ReportReason::SpamScam).await;
        assert_eq!(status(&h, &old), "ACTIVE");
    }
}
