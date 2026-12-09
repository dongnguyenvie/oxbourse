//! `reportUser` (SAF-9..17): the report, its evidence and the block in one transaction.

use chrono::{DateTime, Duration, Utc};
use oxb_infra_ratelimit::Rule;
use oxb_kernel_core::enums::{
    MemberStatus, ModerationPriority, ReportContext, ReportReason, ReportStatus, UserFlagType,
};
use oxb_kernel_core::{AppError, ids};
use oxb_mod_safety_port::Reported;
use oxb_mod_safety_port::rate_limits::REPORTS_PER_DAY;
use serde_json::json;

use super::UseCases;
use crate::domain::constants::{
    DAY, LOW_TRUST_DISMISSED, LOW_TRUST_WINDOW, REPORT_MERGE_WINDOW, URGENT_REASONS,
};
use crate::domain::{Block, Report, errors};

/// A filing (SAF-9).
#[derive(Debug, Clone)]
pub struct ReportUserInput {
    pub user_id: String,
    pub reason: ReportReason,
    pub details: String,
    pub context: ReportContext,
    pub conversation_id: Option<String>,
}

fn secs(d: std::time::Duration) -> Duration {
    Duration::from_std(d).unwrap_or_default()
}

impl UseCases {
    /// Files the report of `reporter_id`.
    pub async fn report_user(
        &self,
        reporter_id: &str,
        input: ReportUserInput,
    ) -> Result<(), AppError> {
        let details = input.details.trim().to_owned();
        if input.reason == ReportReason::Other && details.is_empty() {
            return Err(errors::details_required());
        }
        if !ids::valid(&input.user_id) {
            return Err(errors::not_found());
        }
        self.assert_target(reporter_id, &input.user_id).await?;
        let res = self
            .limiter
            .allow(
                &format!("safety:rl:report:{reporter_id}"),
                Rule {
                    limit: REPORTS_PER_DAY,
                    window: DAY,
                },
            )
            .await
            .map_err(AppError::internal)?;
        if !res.allowed {
            self.core
                .raise_flag_quietly(
                    reporter_id,
                    UserFlagType::RateLimited.as_str(),
                    ModerationPriority::Normal.as_str(),
                    Some(json!({ "cap": "reports.perDay" })),
                )
                .await;
            return Err(AppError::rate_limited_for(res.retry_after));
        }

        let conv_id = self
            .conversation_for(
                reporter_id,
                &input.user_id,
                input.context,
                input.conversation_id.as_deref(),
            )
            .await?;
        let ev = self
            .take_evidence(&input.user_id, conv_id.as_deref())
            .await?;
        let low_trust = self.is_low_trust(reporter_id).await?;

        let now = self.clock.now();
        let repo = self.core.repo();
        let mut tx = self.db.begin().await?;
        let block_created = repo
            .create_block(
                tx.conn(),
                &Block {
                    id: ids::new_string(),
                    blocker_id: reporter_id.to_owned(),
                    blocked_id: input.user_id.clone(),
                    created_at: now,
                },
            )
            .await?;
        let report = self
            .file_or_merge(
                &mut tx,
                reporter_id,
                &input,
                &details,
                conv_id,
                low_trust,
                now,
            )
            .await?;
        let snap = ev.row(&report.id, now)?;
        repo.create_snapshot(tx.conn(), &snap).await?;
        self.publish_new_block(&mut tx, reporter_id, &input.user_id, block_created)
            .await?;
        self.publish_reported(
            &mut tx,
            &Reported {
                report_id: report.id.clone(),
                reporter_id: reporter_id.to_owned(),
                reported_id: input.user_id.clone(),
                reasons: report.reasons.clone(),
                context: report.context.clone(),
                priority: report.priority.clone(),
            },
        )
        .await?;
        tx.commit().await?;

        if let Err(e) = self.auto_hide(&report, input.reason).await {
            tracing::error!(report_id = %report.id, error = %e, "safety: auto-hide check failed");
        }
        Ok(())
    }

    /// Merges the filing into the reporter's open report of the pair (SAF-11) or creates one.
    #[allow(clippy::too_many_arguments)]
    async fn file_or_merge(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        reporter_id: &str,
        input: &ReportUserInput,
        details: &str,
        conv_id: Option<String>,
        low_trust: bool,
        now: DateTime<Utc>,
    ) -> Result<Report, AppError> {
        let repo = self.core.repo();
        let reason = input.reason.as_str().to_owned();
        let open = repo
            .open_report(
                tx.conn(),
                reporter_id,
                &input.user_id,
                now - secs(REPORT_MERGE_WINDOW),
            )
            .await?;
        if let Some(mut open) = open {
            if !open.reasons.contains(&reason) {
                open.reasons.push(reason);
            }
            if !details.is_empty() {
                open.details = Some(details.to_owned());
            }
            if open.conversation_id.is_none() {
                open.conversation_id = conv_id;
            }
            open.priority = priority_of(&open.reasons, &open.priority);
            open.updated_at = now;
            repo.update_report(tx.conn(), &open).await?;
            return Ok(open);
        }
        let reasons = vec![reason];
        let report = Report {
            id: ids::new_string(),
            reporter_id: reporter_id.to_owned(),
            reported_id: input.user_id.clone(),
            priority: priority_of(&reasons, ""),
            reasons,
            details: (!details.is_empty()).then(|| details.to_owned()),
            context: input.context.as_str().to_owned(),
            conversation_id: conv_id,
            status: ReportStatus::Open.as_str().to_owned(),
            is_low_trust: low_trust,
            resolution: None,
            resolved_by_id: None,
            resolved_at: None,
            created_at: now,
            updated_at: now,
        };
        repo.create_report(tx.conn(), &report).await?;
        Ok(report)
    }

    /// The conversation whose messages become evidence: a given id must be shared by the pair;
    /// without one, chat-like contexts use the pair's conversation if any.
    async fn conversation_for(
        &self,
        reporter_id: &str,
        reported_id: &str,
        context: ReportContext,
        given: Option<&str>,
    ) -> Result<Option<String>, AppError> {
        if let Some(given) = given.filter(|g| !g.is_empty()) {
            if !ids::valid(given) {
                return Err(errors::not_found());
            }
            if !self
                .consumers
                .conversations
                .shared(given, reporter_id, reported_id)
                .await?
            {
                return Err(errors::not_found());
            }
            return Ok(Some(given.to_owned()));
        }
        if context == ReportContext::Profile {
            return Ok(None);
        }
        self.consumers
            .conversations
            .of_pair(reporter_id, reported_id)
            .await
    }

    /// SAF-17: banned, or 5+ reports dismissed as not_a_violation in 30 days.
    async fn is_low_trust(&self, reporter_id: &str) -> Result<bool, AppError> {
        if self.consumers.members.status(reporter_id).await?.as_deref()
            == Some(MemberStatus::Banned.as_str())
        {
            return Ok(true);
        }
        let n = self
            .core
            .repo()
            .dismissed_as_not_a_violation(
                self.db.conn(),
                reporter_id,
                self.clock.now() - secs(LOW_TRUST_WINDOW),
            )
            .await?;
        Ok(n >= LOW_TRUST_DISMISSED)
    }
}

/// URGENT once an urgent reason is among the reasons, and it stays.
fn priority_of(reasons: &[String], current: &str) -> String {
    if current == ModerationPriority::Urgent.as_str() {
        return current.to_owned();
    }
    if URGENT_REASONS
        .iter()
        .any(|u| reasons.iter().any(|r| r == u.as_str()))
    {
        return ModerationPriority::Urgent.as_str().to_owned();
    }
    ModerationPriority::Normal.as_str().to_owned()
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::{ReportContext, ReportReason};

    use crate::app::ReportUserInput;
    use crate::app::testing::{Harness, new_id};

    fn input(user: &str, reason: ReportReason, details: &str) -> ReportUserInput {
        ReportUserInput {
            user_id: user.to_owned(),
            reason,
            details: details.to_owned(),
            context: ReportContext::Profile,
            conversation_id: None,
        }
    }

    #[tokio::test]
    async fn report_user_rules() {
        let Some(h) = Harness::with_db() else { return };
        let (me, target) = (h.member(), h.member());
        let code = |e: oxb_kernel_core::AppError| (e.status(), e.code());

        // OTHER needs a note (blank does not count), before anything else is looked at
        for note in ["", "   "] {
            let e = h
                .cases
                .report_user(&me, input(&target, ReportReason::Other, note))
                .await
                .unwrap_err();
            assert_eq!(code(e), (400, "DETAILS_REQUIRED"));
        }
        let e = h
            .cases
            .report_user(&me, input(&me, ReportReason::SpamScam, ""))
            .await
            .unwrap_err();
        assert_eq!(code(e), (400, "INVALID_TARGET"));
        for bad in ["nope".to_owned(), new_id()] {
            let e = h
                .cases
                .report_user(&me, input(&bad, ReportReason::SpamScam, ""))
                .await
                .unwrap_err();
            assert_eq!(code(e), (404, "NOT_FOUND"), "{bad}");
        }
        assert!(h.repo.reports.lock().unwrap().is_empty());

        // files report, snapshot and block, and tells listeners
        h.cases
            .report_user(&me, input(&target, ReportReason::SpamScam, " selling "))
            .await
            .unwrap();
        {
            let reports = h.repo.reports.lock().unwrap();
            assert_eq!(reports.len(), 1);
            let r = &reports[0];
            assert_eq!((&*r.reporter_id, &*r.reported_id), (&*me, &*target));
            assert_eq!(r.reasons, vec!["SPAM_SCAM"]);
            assert_eq!(r.details.as_deref(), Some("selling"));
            assert_eq!(
                (r.status.as_str(), r.priority.as_str(), r.context.as_str()),
                ("OPEN", "NORMAL", "PROFILE")
            );
            assert!(!r.is_low_trust);
            let snaps = h.repo.snapshots.lock().unwrap();
            assert_eq!(snaps.len(), 1);
            assert_eq!(snaps[0].report_id, r.id);
        }
        assert_eq!(h.repo.blocks.lock().unwrap().len(), 1);
        assert_eq!(h.events.topics(), vec!["safety.blocked", "safety.reported"]);

        // a repeat inside 30 days joins the open report: the reasons grow, urgent sticks
        h.cases
            .report_user(&me, input(&target, ReportReason::Harassment, ""))
            .await
            .unwrap();
        h.cases
            .report_user(&me, input(&target, ReportReason::SpamScam, ""))
            .await
            .unwrap();
        {
            let reports = h.repo.reports.lock().unwrap();
            assert_eq!(reports.len(), 1);
            assert_eq!(reports[0].reasons, vec!["SPAM_SCAM", "HARASSMENT"]);
            assert_eq!(reports[0].priority, "URGENT");
            assert_eq!(reports[0].details.as_deref(), Some("selling"));
        }
        assert_eq!(h.repo.blocks.lock().unwrap().len(), 1);
        assert_eq!(h.repo.snapshots.lock().unwrap().len(), 3);
        // after the window a new report is filed
        h.clock.advance_days(31);
        h.cases
            .report_user(&me, input(&target, ReportReason::SpamScam, ""))
            .await
            .unwrap();
        assert_eq!(h.repo.reports.lock().unwrap().len(), 2);
    }

    #[tokio::test]
    async fn report_user_rate_limit_and_trust() {
        let Some(h) = Harness::with_db() else { return };
        let me = h.member();
        let targets: Vec<String> = (0..11).map(|_| h.member()).collect();
        for t in &targets[..10] {
            h.cases
                .report_user(&me, input(t, ReportReason::SpamScam, ""))
                .await
                .unwrap();
        }
        let e = h
            .cases
            .report_user(&me, input(&targets[10], ReportReason::SpamScam, ""))
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (429, "RATE_LIMITED"));
        assert_eq!(h.repo.reports.lock().unwrap().len(), 10);
        // the reporter is flagged for review
        let flags = h.repo.flags_of(&me, "RATE_LIMITED");
        assert_eq!(flags.len(), 1);
        assert_eq!(flags[0].priority, "NORMAL");
        assert_eq!(flags[0].details.as_ref().unwrap()["cap"], "reports.perDay");

        // a banned reporter is low trust
        let banned = h.member();
        h.members
            .status
            .lock()
            .unwrap()
            .insert(banned.clone(), "BANNED".into());
        let t = h.member();
        h.cases
            .report_user(&banned, input(&t, ReportReason::SpamScam, ""))
            .await
            .unwrap();
        // 5 dismissals in 30 days too, 4 are not enough
        let sceptic = h.member();
        *h.repo.dismissed.lock().unwrap() = 4;
        h.cases
            .report_user(&sceptic, input(&t, ReportReason::SpamScam, ""))
            .await
            .unwrap();
        let fifth = h.member();
        *h.repo.dismissed.lock().unwrap() = 5;
        h.cases
            .report_user(&fifth, input(&t, ReportReason::SpamScam, ""))
            .await
            .unwrap();
        let low = |who: &str| {
            h.repo
                .reports
                .lock()
                .unwrap()
                .iter()
                .find(|r| r.reporter_id == who)
                .unwrap()
                .is_low_trust
        };
        assert!(low(&banned));
        assert!(!low(&sceptic));
        assert!(low(&fifth));
    }

    /// Report, snapshot, block and their events land together (Postgres).
    #[tokio::test]
    async fn report_user_one_transaction() {
        let Some(h) = Harness::pg() else { return };
        let (me, target) = (h.member(), h.member());
        h.cases
            .report_user(&me, input(&target, ReportReason::FakeProfile, ""))
            .await
            .unwrap();
        let count = |sql: &'static str| {
            let db = h.db.clone();
            let (me, target) = (me.clone(), target.clone());
            async move { crate::infra::testsql::count2(&db, sql, &me, &target).await }
        };
        assert_eq!(
            count("SELECT count(*) FROM reports WHERE reporter_id::text = $1 AND reported_id::text = $2").await,
            1
        );
        assert_eq!(
            count("SELECT count(*) FROM report_snapshots s JOIN reports r ON r.id = s.report_id WHERE r.reporter_id::text = $1 AND r.reported_id::text = $2").await,
            1
        );
        assert_eq!(
            count(
                "SELECT count(*) FROM blocks WHERE blocker_id::text = $1 AND blocked_id::text = $2"
            )
            .await,
            1
        );
        assert_eq!(h.outbox_rows("safety.blocked", "blockerId", &me).await, 1);
        assert_eq!(h.outbox_rows("safety.reported", "reporterId", &me).await, 1);
    }
}
