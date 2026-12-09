//! `oxb_mod_safety_port`: what other modules may use of the safety module: event topics and
//! payloads, the DTOs of the moderation reads and the flag resolutions (ENG-583). A consumer never
//! depends on `oxb_mod_safety`.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Topic `safety.autoHidden`.
pub const AUTO_HIDDEN: &str = "safety.autoHidden";

/// The payload of `safety.autoHidden`: ids, not entities (ENG-483). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoHidden {
    pub user_id: String,
    /// `underage` or `reports`.
    pub reason: String,
}

/// Topic `safety.blocked`.
pub const BLOCKED: &str = "safety.blocked";

/// The payload of `safety.blocked` (a new block row).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Blocked {
    pub blocker_id: String,
    pub blocked_id: String,
}

/// Topic `safety.flagged`.
pub const FLAGGED: &str = "safety.flagged";

/// The payload of `safety.flagged`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Flagged {
    pub flag_id: String,
    pub user_id: String,
    /// A `UserFlagType`.
    pub r#type: String,
}

/// Topic `safety.reported`.
pub const REPORTED: &str = "safety.reported";

/// The payload of `safety.reported`; moderation re-screens photos for `INAPPROPRIATE_PHOTOS`
/// (MOD-10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reported {
    pub report_id: String,
    pub reporter_id: String,
    pub reported_id: String,
    pub reasons: Vec<String>,
    pub context: String,
    pub priority: String,
}

/// Flag resolutions moderation passes to `resolve_flag` (SAF-22, SAF-28).
pub mod resolutions {
    pub const CLEAR: &str = "CLEAR";
    pub const DISMISS: &str = "DISMISS";
    pub const RESTORE: &str = "RESTORE";
    pub const WARN: &str = "WARN";
    pub const SUSPEND: &str = "SUSPEND";
    pub const BAN: &str = "BAN";
}

/// The hard rate limits of the safety spec (SAF-39).
pub mod rate_limits {
    /// Reports a member may file per day.
    pub const REPORTS_PER_DAY: u32 = 10;
}

/// A report as the moderation queues read it.
#[derive(Debug, Clone, PartialEq)]
pub struct ModerationReport {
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

/// An automatic flag as the moderation flag queue reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct ModerationFlag {
    pub id: String,
    pub user_id: String,
    pub r#type: String,
    pub priority: String,
    pub details: Option<Value>,
    pub resolution: Option<String>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

/// The evidence of a report (SAF-34).
#[derive(Debug, Clone, PartialEq)]
pub struct ModerationSnapshot {
    pub id: String,
    pub report_id: String,
    pub profile_snapshot: Option<Value>,
    pub chat_snapshot: Option<Value>,
    pub created_at: DateTime<Utc>,
}

/// What the report queue shows of a reported member.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ModerationTargetStat {
    pub open_reports: i64,
    pub auto_hidden: bool,
}

/// The report and flag numbers of the moderation home (MOD-92).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModerationCounts {
    pub reports_by_status: HashMap<String, i64>,
    pub oldest_open_report_at: Option<DateTime<Utc>>,
    pub auto_hidden: i64,
    pub open_flags: i64,
}
