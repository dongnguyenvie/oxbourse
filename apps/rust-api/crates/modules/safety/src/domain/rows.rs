//! The rows of `blocks`, `reports`, `report_snapshots` and `user_flags`.

use chrono::{DateTime, Utc};
use serde_json::Value;

/// A row of `blocks` (SAF-1..8). There is no unblock; rows go with the account purge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    pub id: String,
    pub blocker_id: String,
    pub blocked_id: String,
    pub created_at: DateTime<Utc>,
}

/// A row of `reports` (SAF-9..17).
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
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
    pub updated_at: DateTime<Utc>,
}

/// A row of `report_snapshots`: the immutable evidence of one filing (SAF-34).
#[derive(Debug, Clone, PartialEq)]
pub struct ReportSnapshot {
    pub id: String,
    pub report_id: String,
    pub profile_snapshot: Option<Value>,
    pub chat_snapshot: Option<Value>,
    pub created_at: DateTime<Utc>,
}

/// A row of `user_flags`: one unresolved per member and type (SAF-38).
#[derive(Debug, Clone, PartialEq)]
pub struct UserFlag {
    pub id: String,
    pub user_id: String,
    pub r#type: String,
    pub priority: String,
    pub details: Option<Value>,
    pub resolution: Option<String>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}
