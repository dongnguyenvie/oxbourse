//! `oxb_mod_users_port`: what other modules may use of the users module: DTOs, event topics and
//! payloads (ENG-583). A consumer never depends on `oxb_mod_users`; it declares the trait it needs
//! in its own crate and `oxb_app` adapts the provider of `oxb_mod_users` to it in
//! `adapters/<consumer>_users.rs`.

#![deny(missing_docs)]
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use serde::{Deserialize, Serialize};

pub mod chats;
pub mod notifications;
pub mod safety;
pub mod subscriptions;
pub mod support;

/// Topic `users.onboarded`: onboarding finished, the member is now ACTIVE (ACC-182).
pub const ONBOARDED: &str = "users.onboarded";

/// The payload of `users.onboarded`: ids, not entities (ENG-483). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Onboarded {
    /// User id.
    pub user_id: String,
}

/// The users row as sign-in reads and creates it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthMember {
    /// Id.
    pub id: String,
    /// Email.
    pub email: String,
    /// Phone.
    pub phone: Option<String>,
    /// Name.
    pub name: Option<String>,
    /// Status.
    pub status: String,
    /// Suspended until.
    pub suspended_until: Option<DateTime<Utc>>,
    /// Deleted at.
    pub deleted_at: Option<DateTime<Utc>>,
    /// Purge after.
    pub purge_after: Option<DateTime<Utc>>,
    /// Purged at.
    pub purged_at: Option<DateTime<Utc>>,
    /// Onboarding completed at.
    pub onboarding_completed_at: Option<DateTime<Utc>>,
    /// Created at.
    pub created_at: DateTime<Utc>,
    /// Updated at.
    pub updated_at: DateTime<Utc>,
}

/// Why `AuthMembersProvider::create` failed.
#[derive(Debug)]
pub enum CreateAuthMemberError {
    /// The email or phone is taken (a unique violation: two first sign-ins raced).
    Conflict,
    /// Any other failure.
    Other(AppError),
}

impl From<CreateAuthMemberError> for AppError {
    fn from(e: CreateAuthMemberError) -> Self {
        match e {
            CreateAuthMemberError::Conflict => AppError::internal("users: unique violation"),
            CreateAuthMemberError::Other(e) => e,
        }
    }
}

/// Topic `users.deleted`: the member deleted their account (ACC-60); the sessions end and the
/// purge is scheduled.
pub const DELETED: &str = "users.deleted";

/// The payload of `users.deleted`: ids, not entities (ENG-483). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Deleted {
    /// User id.
    pub user_id: String,
}

/// Topic `users.restored`: a deleted account was restored within the 30 days (ACC-62).
pub const RESTORED: &str = "users.restored";

/// The payload of `users.restored`: ids, not entities (ENG-483). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    /// User id.
    pub user_id: String,
}

/// Topic `users.purged`: the purge removed the member's data (ACC-61); modules owning member data
/// listen and delete or anonymise their rows.
pub const PURGED: &str = "users.purged";

/// The payload of `users.purged`: ids, not entities (ENG-483). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Purged {
    /// User id.
    pub user_id: String,
}
