//! What the use cases need from storage and from other modules. The repository speaks
//! `oxb_kernel_db::Conn` and `DbError`, never a sqlx type. The consumer traits are what auth needs
//! from users, appconfig and moderation; `oxb_app` adapts the providers in
//! `adapters/auth_<provider>.rs` (ENG-583).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, DbError};
use oxb_mod_auth_port::{AppealOffer, BanListQuery};
use oxb_mod_users_port::{AuthMember, CreateAuthMemberError};

use crate::domain::{Consent, Identity, Session};

/// The `sessions` and `consents` tables.
#[async_trait]
pub trait Repository: Send + Sync {
    /// Inserts `row` after deleting the sessions of the same user and device and revoking the
    /// oldest live ones beyond `max - 1`; returns the ids of the deleted and revoked sessions. Run
    /// it inside a transaction.
    async fn create_session(
        &self,
        conn: Conn<'_>,
        row: &Session,
        max: usize,
    ) -> Result<Vec<String>, DbError>;
    /// The session, or `None` (a malformed id is no row).
    async fn find_session(&self, conn: Conn<'_>, id: &str) -> Result<Option<Session>, DbError>;
    /// The session whose current or previous refresh hash is `hash`.
    async fn find_session_by_refresh_hash(
        &self,
        conn: Conn<'_>,
        hash: &str,
    ) -> Result<Option<Session>, DbError>;
    /// The session when it is neither revoked nor expired at `now`.
    async fn find_live_session(
        &self,
        conn: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<Option<Session>, DbError>;
    /// Rotates the refresh hash from `old_hash` to `row.refresh_token_hash` and stamps expiry, use,
    /// ip and user agent from `row`; `false` when the session moved on or was revoked meanwhile.
    async fn rotate_session(
        &self,
        conn: Conn<'_>,
        row: &Session,
        old_hash: &str,
    ) -> Result<bool, DbError>;
    /// Revokes the session if live.
    async fn revoke_session(
        &self,
        conn: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;
    /// Revokes the session if live and owned by `user_id`; `true` when a row changed.
    async fn revoke_own_session(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError>;
    /// Revokes every live session of the member; returns their ids.
    async fn revoke_all_sessions(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<String>, DbError>;
    /// The live sessions of the member, most recently used first.
    async fn list_active_sessions(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        now: DateTime<Utc>,
    ) -> Result<Vec<Session>, DbError>;
    /// Whether the member accepted `version` of `document`.
    async fn has_consent(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        document: &str,
        version: &str,
    ) -> Result<bool, DbError>;
    /// The consents of a member, oldest first.
    async fn list_consents(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<Consent>, DbError>;
    /// Inserts consent rows.
    async fn create_consents(&self, conn: Conn<'_>, rows: &[Consent]) -> Result<(), DbError>;
    /// The member ids of the identities whose provider subject is `subject`.
    async fn user_ids_by_subject(
        &self,
        conn: Conn<'_>,
        subject: &str,
    ) -> Result<Vec<String>, DbError>;
    /// The identity of `provider` and `subject`, or `None`.
    async fn find_identity(
        &self,
        conn: Conn<'_>,
        provider: &str,
        subject: &str,
    ) -> Result<Option<Identity>, DbError>;
    /// An identity holding `email` as verified, or `None`.
    async fn find_identity_by_verified_email(
        &self,
        conn: Conn<'_>,
        email: &str,
    ) -> Result<Option<Identity>, DbError>;
    /// Inserts the identity; a taken provider subject is a unique violation (`DbError`
    /// `constraint_kind` `Unique`).
    async fn create_identity(&self, conn: Conn<'_>, row: &Identity) -> Result<(), DbError>;

    /// The member's identities, oldest first.
    async fn list_identities(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Vec<Identity>, DbError>;

    /// Serialises the identity changes of one member until the transaction ends.
    async fn lock_identities(&self, conn: Conn<'_>, user_id: &str) -> Result<(), DbError>;

    /// Removes one identity.
    async fn delete_identity(&self, conn: Conn<'_>, id: &str) -> Result<(), DbError>;

    /// Upserts the EMAIL identity; the previous identity email, empty when none.
    async fn set_email_identity(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        email: &str,
        now: DateTime<Utc>,
    ) -> Result<String, DbError>;

    /// Another member's identity holds the address.
    async fn email_taken(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        email: &str,
    ) -> Result<bool, DbError>;

    /// Marks an identity's email as verified (a code sign-in proved the inbox, ACC-203).
    async fn mark_identity_verified(
        &self,
        conn: Conn<'_>,
        id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;

    /// The member's password hash (ACC-196), or `None` when no password is set.
    async fn find_password_hash(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Option<String>, DbError>;

    /// Sets or replaces the member's password hash.
    async fn set_password_hash(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        hash: &str,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;

    /// Removes the member's password; `true` when there was one.
    async fn delete_password_hash(&self, conn: Conn<'_>, user_id: &str) -> Result<bool, DbError>;

    /// Deletes the sessions, identities, consents and password rows of a member.
    async fn purge_member(&self, conn: Conn<'_>, user_id: &str) -> Result<(), DbError>;
}

/// The members table as sign-in needs it; adapted from `oxb_mod_users::AuthMembersProvider` in
/// `adapters/auth_users.rs`.
#[async_trait]
pub trait Members: Send + Sync {
    /// The member, or `None`.
    async fn find(&self, conn: Conn<'_>, id: &str) -> Result<Option<AuthMember>, AppError>;
    /// Inserts the member (sign-up); a taken email is
    /// [`CreateAuthMemberError::Conflict`].
    async fn create(&self, conn: Conn<'_>, m: &AuthMember) -> Result<(), CreateAuthMemberError>;
    /// Sets the display name.
    async fn set_name(&self, conn: Conn<'_>, id: &str, name: &str) -> Result<(), AppError>;
    /// Stamps `last_active_at` at most once per `throttle`.
    async fn touch_last_active(
        &self,
        conn: Conn<'_>,
        id: &str,
        throttle: Duration,
    ) -> Result<(), AppError>;
}

/// The versions of the legal documents a member must hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegalVersions {
    pub terms: String,
    pub privacy: String,
}

/// The current legal versions; adapted from `oxb_mod_appconfig::LegalProvider` in
/// `adapters/auth_appconfig.rs`.
#[async_trait]
pub trait Legal: Send + Sync {
    async fn consent_versions(&self) -> Result<LegalVersions, AppError>;
}

/// Whether any identity value is on the ban list (ACC-70).
#[async_trait]
pub trait BanListChecker: Send + Sync {
    async fn is_banned(&self, q: &BanListQuery) -> Result<bool, AppError>;
}

/// The appeal fields of a ban or suspension refusal.
#[async_trait]
pub trait SanctionAppeals: Send + Sync {
    async fn for_user(&self, user_id: &str) -> Result<AppealOffer, AppError>;
    async fn for_ban_list(&self, q: &BanListQuery) -> Result<AppealOffer, AppError>;
}

/// The providers of other modules the auth module consumes, adapted by `oxb_app`.
pub struct Consumers {
    pub members: Arc<dyn Members>,
    pub legal: Arc<dyn Legal>,
    pub ban_list: Arc<dyn BanListChecker>,
    pub appeals: Arc<dyn SanctionAppeals>,
}
