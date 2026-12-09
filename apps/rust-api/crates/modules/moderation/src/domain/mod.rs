//! Entities and rules of the moderation module, no IO.

pub mod ban;
pub mod jobs;

use std::time::Duration;

use chrono::{DateTime, Utc};

/// The job lane of the module.
pub const LANE: &str = "moderation";

/// Shortest note a staff decision carries (MOD-17).
pub const NOTE_MIN: usize = 10;
/// Longest suspension a moderator can set, in days (MOD-16).
pub const SUSPEND_DAYS_MAX: i64 = 90;
/// The most expired suspensions one sweep ends.
pub const SWEEP_LIMIT: i64 = 500;
/// The most actions the member history returns.
pub const ACTIONS_SHOWN: i64 = 100;
/// The reason of a ban an appeal cannot reach (MOD-22).
pub const UNAPPEALABLE_REASON: &str = "underage";

/// Shortest and longest appeal message, in characters (MOD-82).
pub const APPEAL_MESSAGE_MIN: usize = 20;
pub const APPEAL_MESSAGE_MAX: usize = 2000;
/// How long an appeal token lives (MOD-81).
pub const APPEAL_TOKEN_TTL: Duration = Duration::from_secs(30 * 60);
/// Appeals one IP files per window (MOD-82).
pub const APPEAL_RATE_MAX: u32 = 5;
pub const APPEAL_RATE_WINDOW: Duration = Duration::from_secs(3600);
/// Reports shown with an appeal (MOD-84).
pub const APPEAL_REPORTS_SHOWN: i64 = 20;
/// The reason key of the restore an overturn runs (MOD-86).
pub const APPEAL_OVERTURNED_REASON: &str = "appeal_overturned";

/// How long a claim on a queue item lives (MOD-12).
pub const CLAIM_TTL: Duration = Duration::from_secs(30 * 60);
/// How long a signed evidence image lives.
pub const IMAGE_URL_TTL: Duration = Duration::from_secs(10 * 60);
/// The report states that still wait for a moderator.
pub const OPEN_REPORT_STATUSES: [&str; 2] = ["OPEN", "IN_REVIEW"];
/// `moderation_claims.item_type` of a report.
pub const ITEM_REPORT: &str = "REPORT";

/// A live row of `moderation_claims`.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimRow {
    pub item_id: String,
    pub moderator_id: String,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// A report as the queues read it.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportRow {
    pub id: String,
    pub reporter_id: String,
    pub reported_id: String,
    pub reasons: Vec<String>,
    pub details: Option<String>,
    pub context: String,
    pub conversation_id: Option<String>,
    pub status: String,
    pub priority: String,
    pub is_low_trust: bool,
    pub resolution: Option<String>,
    pub resolved_by_id: Option<String>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// An automatic flag as the flag queue reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct FlagRow {
    pub id: String,
    pub user_id: String,
    pub r#type: String,
    pub priority: String,
    pub details: Option<serde_json::Value>,
    pub resolution: Option<String>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

/// The evidence of a report.
#[derive(Debug, Clone, PartialEq)]
pub struct SnapshotRow {
    pub id: String,
    pub profile_snapshot: Option<serde_json::Value>,
    pub chat_snapshot: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

/// What the report queue shows of a reported member.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TargetStat {
    pub open_reports: i64,
    pub auto_hidden: bool,
}

/// The report and flag numbers of the moderation home (MOD-92).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReportCounts {
    pub reports_by_status: std::collections::HashMap<String, i64>,
    pub oldest_open_report_at: Option<DateTime<Utc>>,
    pub auto_hidden: i64,
    pub open_flags: i64,
}

/// A row of `ban_appeals`.
#[derive(Debug, Clone, PartialEq)]
pub struct Appeal {
    pub id: String,
    pub user_id: String,
    pub action_id: String,
    pub sanction_type: String,
    pub message: String,
    pub locale: String,
    pub status: String,
    pub note: Option<String>,
    pub decided_by_id: Option<String>,
    pub decided_at: Option<DateTime<Utc>>,
    pub ip: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// A report on a member as the appeal queue shows it (MOD-84).
#[derive(Debug, Clone, PartialEq)]
pub struct ReportSummary {
    pub id: String,
    pub reported_id: String,
    pub reasons: Vec<String>,
    pub details: Option<String>,
    pub status: String,
    pub resolution: Option<String>,
    pub evidence_count: i64,
    pub created_at: DateTime<Utc>,
}

/// A moderation action.
#[derive(Debug, Clone, PartialEq)]
pub struct Action {
    pub id: String,
    pub user_id: String,
    pub r#type: String,
    pub reason: String,
    pub note: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub actor_id: Option<String>,
    pub report_id: Option<String>,
    pub acknowledged_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// A banned identity value, stored as its keyed hash.
#[derive(Debug, Clone, PartialEq)]
pub struct BanEntry {
    pub id: String,
    pub kind: String,
    pub value_hash: String,
    pub reason: String,
    pub note: Option<String>,
    pub user_id: Option<String>,
    pub action_id: Option<String>,
    pub actor_id: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// The state of a member as an action reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct MemberState {
    pub status: String,
    pub suspended_until: Option<DateTime<Utc>>,
    pub onboarding_completed: bool,
}

/// A transition an action applies to the member.
#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    pub status: String,
    pub suspended_until: Option<DateTime<Utc>>,
}

/// An identity value of a member to ban: its kind (`EMAIL`, `PROVIDER_SUBJECT`, `PHONE`) and value.
#[derive(Debug, Clone, PartialEq)]
pub struct IdentityValue {
    pub kind: String,
    pub value: String,
}

/// Longest wait of the delayed `end-suspension` job.
pub fn until(now: DateTime<Utc>, at: DateTime<Utc>) -> Duration {
    (at - now).to_std().unwrap_or(Duration::ZERO)
}

/// Whether a note is long enough once trimmed (MOD-17).
pub fn note_ok(note: &str) -> bool {
    note.trim().chars().count() >= NOTE_MIN
}
