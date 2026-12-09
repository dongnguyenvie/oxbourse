//! The traits the safety use cases need: the repository (implemented in `infra`) and the providers
//! of other modules (adapted in `oxb_app`, ENG-583). No sqlx, no axum.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, DbError};
use oxb_mod_safety_port::{
    ModerationCounts, ModerationFlag, ModerationReport, ModerationSnapshot, ModerationTargetStat,
};
use serde_json::Value;

use crate::domain::{Block, Report, ReportSnapshot, UserFlag};

/// A block the member made, for the data export (ACC-141).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportBlock {
    pub blocked_id: String,
    pub at: DateTime<Utc>,
}

/// A report the member filed, for the data export.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportReport {
    pub reported_id: String,
    pub reasons: Vec<String>,
    pub details: Option<String>,
    pub context: String,
    pub status: String,
    pub at: DateTime<Utc>,
}

/// The safety part of the member's data export: what the member did, never what was done about
/// them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Export {
    pub blocks: Vec<ExportBlock>,
    pub reports: Vec<ExportReport>,
}

/// Blocks, reports, snapshots and flags. Every method takes the [`Conn`] of the caller's
/// transaction or the pool.
#[async_trait]
pub trait Repository: Send + Sync {
    /// Inserts the pair; false when it already existed.
    async fn create_block(&self, conn: Conn<'_>, b: &Block) -> Result<bool, DbError>;
    /// The ids among `ids` in a block with the viewer, either way.
    async fn blocked_among(
        &self,
        conn: Conn<'_>,
        viewer_id: &str,
        ids: &[String],
    ) -> Result<Vec<String>, DbError>;
    /// The members in a block with `user_id`, either way.
    async fn blocked_ids(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<String>, DbError>;
    /// A block between `a` and `b`, either way.
    async fn is_blocked(&self, conn: Conn<'_>, a: &str, b: &str) -> Result<bool, DbError>;
    /// Deletes every block the member is part of.
    async fn delete_blocks_of(&self, conn: Conn<'_>, user_id: &str) -> Result<(), DbError>;

    /// The reporter's open report of the reported member created since.
    async fn open_report(
        &self,
        conn: Conn<'_>,
        reporter_id: &str,
        reported_id: &str,
        since: DateTime<Utc>,
    ) -> Result<Option<Report>, DbError>;
    async fn create_report(&self, conn: Conn<'_>, r: &Report) -> Result<(), DbError>;
    /// Saves what a merged filing changes.
    async fn update_report(&self, conn: Conn<'_>, r: &Report) -> Result<(), DbError>;
    async fn create_snapshot(&self, conn: Conn<'_>, s: &ReportSnapshot) -> Result<(), DbError>;
    /// The reporter's reports dismissed as NOT_A_VIOLATION since.
    async fn dismissed_as_not_a_violation(
        &self,
        conn: Conn<'_>,
        reporter_id: &str,
        since: DateTime<Utc>,
    ) -> Result<i64, DbError>;
    /// Distinct reporters of open, trusted, not-dismissed reports since.
    async fn trusted_open_reporters(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
        since: DateTime<Utc>,
    ) -> Result<i64, DbError>;
    /// Sets every open report of the member to URGENT.
    async fn raise_open_reports_to_urgent(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError>;

    /// The member's unresolved flag of the type.
    async fn open_flag(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        typ: &str,
    ) -> Result<Option<UserFlag>, DbError>;
    async fn has_open_flag(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        typ: &str,
    ) -> Result<bool, DbError>;
    async fn create_flag(&self, conn: Conn<'_>, f: &UserFlag) -> Result<(), DbError>;
    async fn set_flag_priority(
        &self,
        conn: Conn<'_>,
        flag_id: &str,
        priority: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// Closes the open flag of the type; false when none was open.
    async fn resolve_flag(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        typ: &str,
        resolution: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError>;
    /// The members with an open AUTO_HIDDEN flag.
    async fn auto_hidden_ids(&self, conn: Conn<'_>) -> Result<Vec<String>, DbError>;

    /// The blocks the member made and the reports they filed, oldest first.
    async fn export(&self, conn: Conn<'_>, user_id: &str) -> Result<Export, DbError>;
}

/// The reads and writes the moderation module makes on reports, snapshots and flags. Every method
/// takes the [`Conn`] of the moderation transaction, so a sanction closes the reports with it
/// (MOD-17, MOD-31).
#[async_trait]
pub trait ModerationRepository: Send + Sync {
    /// The reports of `statuses` (and `reason` when set), in the MOD-31 order.
    async fn report_queue(
        &self,
        conn: Conn<'_>,
        statuses: &[String],
        reason: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<ModerationReport>, DbError>;
    async fn report_by_id(
        &self,
        conn: Conn<'_>,
        id: &str,
    ) -> Result<Option<ModerationReport>, DbError>;
    /// The other reports against `reported_id`, newest first.
    async fn reports_of_target(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
        except_id: &str,
        limit: i64,
    ) -> Result<Vec<ModerationReport>, DbError>;
    /// For each of `user_ids`, its newest `per_member` reports, newest first.
    async fn reports_about_members(
        &self,
        conn: Conn<'_>,
        user_ids: &[String],
        per_member: i64,
    ) -> Result<Vec<ModerationReport>, DbError>;
    async fn reports_by(
        &self,
        conn: Conn<'_>,
        reporter_id: &str,
        limit: i64,
    ) -> Result<Vec<ModerationReport>, DbError>;
    /// The OPEN and IN_REVIEW reports against `reported_id`.
    async fn open_reports_of_target(
        &self,
        conn: Conn<'_>,
        reported_id: &str,
    ) -> Result<Vec<ModerationReport>, DbError>;
    async fn close_reports(
        &self,
        conn: Conn<'_>,
        ids: &[String],
        status: &str,
        resolution: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// Closes one open report; false when it was no longer open.
    async fn close_report(
        &self,
        conn: Conn<'_>,
        id: &str,
        status: &str,
        resolution: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError>;
    async fn count_open_reports(&self, conn: Conn<'_>, reported_id: &str) -> Result<i64, DbError>;
    async fn target_stats(
        &self,
        conn: Conn<'_>,
        ids: &[String],
    ) -> Result<HashMap<String, ModerationTargetStat>, DbError>;
    /// The reporters of the reports filed in `[start, end)`, one per report.
    async fn reporters_between(
        &self,
        conn: Conn<'_>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<String>, DbError>;
    async fn reported_user_of(
        &self,
        conn: Conn<'_>,
        report_id: &str,
    ) -> Result<Option<String>, DbError>;
    /// The ids of `ids` with an unresolved flag.
    async fn flagged_among(&self, conn: Conn<'_>, ids: &[String]) -> Result<Vec<String>, DbError>;
    /// The ids of `ids` with an OPEN report against them.
    async fn open_reported_among(
        &self,
        conn: Conn<'_>,
        ids: &[String],
    ) -> Result<Vec<String>, DbError>;
    async fn snapshots(
        &self,
        conn: Conn<'_>,
        report_id: &str,
    ) -> Result<Vec<ModerationSnapshot>, DbError>;
    async fn evidence_counts(
        &self,
        conn: Conn<'_>,
        report_ids: &[String],
    ) -> Result<HashMap<String, i64>, DbError>;
    /// The unresolved flags (of `typ` when not empty), urgent first, then oldest.
    async fn flag_queue(
        &self,
        conn: Conn<'_>,
        typ: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<ModerationFlag>, DbError>;
    async fn flag_by_id(&self, conn: Conn<'_>, id: &str)
    -> Result<Option<ModerationFlag>, DbError>;
    async fn flags_of(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<ModerationFlag>, DbError>;
    async fn resolve_flag_by_id(
        &self,
        conn: Conn<'_>,
        id: &str,
        resolution: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError>;
    async fn counts(&self, conn: Conn<'_>) -> Result<ModerationCounts, DbError>;
}

/// What safety asks of the users module.
#[async_trait]
pub trait Members: Send + Sync {
    /// A member account that is not purged.
    async fn exists(&self, user_id: &str) -> Result<bool, AppError>;
    /// The member status; `None` when there is no such member.
    async fn status(&self, user_id: &str) -> Result<Option<String>, AppError>;
    /// Moves the status from one value to another inside the caller's transaction; false when it
    /// was not `from`.
    async fn transition_status(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        from: &str,
        to: &str,
    ) -> Result<bool, AppError>;
}

/// The member name as evidence (SAF-34).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileText {
    pub first_name: Option<String>,
}

/// A live photo of a member, any moderation status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePhoto {
    pub id: String,
    pub position: i32,
    pub moderation_status: String,
    pub key: String,
    pub bucket: String,
}

/// What safety asks of the users and photos modules for a report's evidence.
#[async_trait]
pub trait Snapshots: Send + Sync {
    /// The profile text and every live photo; no text when the member has no account.
    async fn snapshot(
        &self,
        user_id: &str,
    ) -> Result<(Option<ProfileText>, Vec<SourcePhoto>), AppError>;
}

/// A message kept as evidence (SAF-34).
#[derive(Debug, Clone, PartialEq)]
pub struct ChatMessage {
    pub id: String,
    pub sender_id: String,
    pub kind: String,
    pub text: Option<String>,
    pub created_at: DateTime<Utc>,
    pub photo_status: Option<String>,
    pub photo_key: Option<String>,
    pub photo_bucket: Option<String>,
    pub unsent_at: Option<DateTime<Utc>>,
}

/// What safety asks of the chats module.
#[async_trait]
pub trait Conversations: Send + Sync {
    /// A conversation both members belong to.
    async fn shared(&self, conversation_id: &str, a: &str, b: &str) -> Result<bool, AppError>;
    /// The 1-1 conversation of the pair.
    async fn of_pair(&self, a: &str, b: &str) -> Result<Option<String>, AppError>;
    /// The last `limit` messages, oldest first, deleted and unsent ones included, and whether the
    /// conversation still exists.
    async fn last(
        &self,
        conversation_id: &str,
        limit: i64,
    ) -> Result<(Vec<ChatMessage>, bool), AppError>;
}

/// Copies objects inside the bucket (`evidence/<uuid>/...`).
#[async_trait]
pub trait Objects: Send + Sync {
    async fn copy(&self, src_key: &str, dst_key: &str) -> Result<(), AppError>;
}

/// The providers the safety module consumes, bound at boot by `oxb_app::modules::safety`.
#[derive(Clone)]
pub struct Consumers {
    pub members: Arc<dyn Members>,
    pub snapshots: Arc<dyn Snapshots>,
    pub conversations: Arc<dyn Conversations>,
    pub objects: Arc<dyn Objects>,
}

/// A JSON document as the evidence stores it.
pub type Document = Value;
