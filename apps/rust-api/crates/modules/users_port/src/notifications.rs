//! What the notifications module reads of a member.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// What the notifications module reads of a member to send marketing mail or to register a push
/// token: the address, the name and locale, and the flags that make a member ineligible (MKT-9).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailMember {
    /// Id.
    pub id: String,
    /// Email.
    pub email: String,
    /// First name.
    pub first_name: Option<String>,
    /// Locale.
    pub locale: String,
    /// Status.
    pub status: String,
    /// Deleted at.
    pub deleted_at: Option<DateTime<Utc>>,
    /// Is active.
    pub is_active: bool,
}

/// Narrows the eligible members (MKT-9, MKT-8) to a campaign segment; both `None` is every eligible
/// member.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailAudienceQuery {
    /// Keeps onboarded members whose last activity (or onboarding completion) is before it.
    pub inactive_before: Option<DateTime<Utc>>,
    /// Keeps members still onboarding who signed up before it.
    pub onboarding_created_before: Option<DateTime<Utc>>,
}

/// One member a campaign may reach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailAudienceMember {
    /// Id.
    pub id: String,
    /// Email.
    pub email: String,
    /// Locale.
    pub locale: String,
}

/// A member as the push gate reads them: an account that is suspended, banned or deleted is never
/// returned.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushMember {
    /// Id.
    pub id: String,
    /// Status.
    pub status: String,
    /// First name.
    pub first_name: Option<String>,
    /// Locale.
    pub locale: String,
    /// True once the account is purged.
    pub purged: bool,
}
