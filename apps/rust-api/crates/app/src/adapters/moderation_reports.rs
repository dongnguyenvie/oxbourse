//! `oxb_mod_moderation` consumes the reports of the safety module for the appeal queue (ENG-583).

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use std::collections::HashMap;

use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, Db};
use oxb_kernel_platform::Deps;
use oxb_mod_moderation::Reports;
use oxb_mod_moderation::domain::{ReportCounts, ReportRow, ReportSummary, SnapshotRow, TargetStat};
use oxb_mod_safety::SafetyProvider;

macro_rules! row {
    ($r:expr) => {{
        let r = $r;
        ReportRow {
            id: r.id,
            reporter_id: r.reporter_id,
            reported_id: r.reported_id,
            reasons: r.reasons,
            details: r.details,
            context: r.context,
            conversation_id: r.conversation_id,
            status: r.status,
            priority: r.priority,
            is_low_trust: r.is_low_trust,
            resolution: r.resolution,
            resolved_by_id: r.resolved_by_id,
            resolved_at: r.resolved_at,
            created_at: r.created_at,
        }
    }};
}

macro_rules! snapshot {
    ($s:expr) => {{
        let s = $s;
        SnapshotRow {
            id: s.id,
            profile_snapshot: s.profile_snapshot,
            chat_snapshot: s.chat_snapshot,
            created_at: s.created_at,
        }
    }};
}

pub struct ModerationReports {
    safety: SafetyProvider,
    db: Db,
}

impl ModerationReports {
    pub fn new(deps: &Deps) -> Self {
        Self {
            safety: oxb_mod_safety::provider(deps),
            db: deps.db.clone(),
        }
    }
}

#[async_trait]
impl Reports for ModerationReports {
    async fn reports_about(
        &self,
        user_ids: &[String],
        per_member: i64,
    ) -> Result<Vec<ReportSummary>, AppError> {
        let repo = self.safety.moderation();
        let rows = repo
            .reports_about_members(self.db.conn(), user_ids, per_member)
            .await?;
        let ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
        let counts = if ids.is_empty() {
            Default::default()
        } else {
            repo.evidence_counts(self.db.conn(), &ids).await?
        };
        Ok(rows
            .into_iter()
            .map(|r| ReportSummary {
                evidence_count: counts.get(&r.id).copied().unwrap_or(0),
                id: r.id,
                reported_id: r.reported_id,
                reasons: r.reasons,
                details: r.details,
                status: r.status,
                resolution: r.resolution,
                created_at: r.created_at,
            })
            .collect())
    }

    async fn report_queue(
        &self,
        conn: Conn<'_>,
        statuses: &[String],
        reason: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<ReportRow>, AppError> {
        let rows = self
            .safety
            .moderation()
            .report_queue(conn, statuses, reason, offset, limit)
            .await?;
        Ok(rows.into_iter().map(|r| row!(r)).collect())
    }

    async fn report(&self, conn: Conn<'_>, id: &str) -> Result<Option<ReportRow>, AppError> {
        Ok(self
            .safety
            .moderation()
            .report_by_id(conn, id)
            .await?
            .map(|r| row!(r)))
    }

    async fn reports_of_target(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
        except_id: &str,
        limit: i64,
    ) -> Result<Vec<ReportRow>, AppError> {
        let rows = self
            .safety
            .moderation()
            .reports_of_target(conn, reported_id, except_id, limit)
            .await?;
        Ok(rows.into_iter().map(|r| row!(r)).collect())
    }

    async fn reports_by(
        &self,
        conn: Conn<'_>,
        reporter_id: &str,
        limit: i64,
    ) -> Result<Vec<ReportRow>, AppError> {
        let rows = self
            .safety
            .moderation()
            .reports_by(conn, reporter_id, limit)
            .await?;
        Ok(rows.into_iter().map(|r| row!(r)).collect())
    }

    async fn open_reports_of_target(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
    ) -> Result<Vec<ReportRow>, AppError> {
        let rows = self
            .safety
            .moderation()
            .open_reports_of_target(conn, reported_id)
            .await?;
        Ok(rows.into_iter().map(|r| row!(r)).collect())
    }

    async fn close_reports(
        &self,
        conn: Conn<'_>,
        ids: &[String],
        status: &str,
        resolution: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), AppError> {
        Ok(self
            .safety
            .moderation()
            .close_reports(conn, ids, status, resolution, actor_id, at)
            .await?)
    }

    async fn close_report(
        &self,
        conn: Conn<'_>,
        id: &str,
        status: &str,
        resolution: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, AppError> {
        Ok(self
            .safety
            .moderation()
            .close_report(conn, id, status, resolution, actor_id, at)
            .await?)
    }

    async fn count_open_reports(&self, conn: Conn<'_>, reported_id: &str) -> Result<i64, AppError> {
        Ok(self
            .safety
            .moderation()
            .count_open_reports(conn, reported_id)
            .await?)
    }

    async fn target_stats(
        &self,
        conn: Conn<'_>,
        ids: &[String],
    ) -> Result<HashMap<String, TargetStat>, AppError> {
        let stats = self.safety.moderation().target_stats(conn, ids).await?;
        Ok(stats
            .into_iter()
            .map(|(k, v)| {
                (
                    k,
                    TargetStat {
                        open_reports: v.open_reports,
                        auto_hidden: v.auto_hidden,
                    },
                )
            })
            .collect())
    }

    async fn snapshots(
        &self,
        conn: Conn<'_>,
        report_id: &str,
    ) -> Result<Vec<SnapshotRow>, AppError> {
        let rows = self.safety.moderation().snapshots(conn, report_id).await?;
        Ok(rows.into_iter().map(|r| snapshot!(r)).collect())
    }

    async fn counts(&self, conn: Conn<'_>) -> Result<ReportCounts, AppError> {
        let c = self.safety.moderation().counts(conn).await?;
        Ok(ReportCounts {
            reports_by_status: c.reports_by_status,
            oldest_open_report_at: c.oldest_open_report_at,
            auto_hidden: c.auto_hidden,
            open_flags: c.open_flags,
        })
    }
}
