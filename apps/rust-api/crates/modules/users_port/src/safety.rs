//! What the safety module reads of a member.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// The account of a member as other modules read it (profiles, safety, moderation).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    /// Id.
    pub id: String,
    /// Status.
    pub status: String,
    /// First name.
    pub first_name: Option<String>,
    /// Last active at.
    pub last_active_at: Option<DateTime<Utc>>,
    /// Locale.
    pub locale: String,
    /// Suspended until.
    pub suspended_until: Option<DateTime<Utc>>,
    /// Onboarding done.
    pub onboarding_done: bool,
    /// Purged.
    pub purged: bool,
}

/// The phone and email identities of a member (ACC-73 canonical forms).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafetyIdentities {
    /// Phones.
    pub phones: Vec<String>,
    /// Emails.
    pub emails: Vec<String>,
}
