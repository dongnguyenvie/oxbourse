//! What the subscriptions module reads of a member.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// What subscriptions reads about a member's account (SUB-32..35).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubscriptionAccount {
    /// Status.
    pub status: String,
    /// Deleted.
    pub deleted: bool,
    /// Created at.
    pub created_at: DateTime<Utc>,
    /// Onboarding completed at.
    pub onboarding_completed_at: Option<DateTime<Utc>>,
}
