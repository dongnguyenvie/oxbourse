//! What the users module needs from the auth module: sessions, restore token and identities
//! (ENG-567, ENG-583). `oxb_app` adapts the provider of `oxb_mod_auth` to it in
//! `adapters/users_auth.rs`; RB-3.6 extends it with the identity calls.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::Locale;
use oxb_kernel_db::Conn;
use oxb_mod_auth_port::{
    AuthPayload, BanListQuery, ClientMeta, DeviceInput, OtpChallenge, UserConsent, UserIdentity,
    UserSession, VerifiedIdentity,
};

/// The auth module as the users module consumes it.
#[async_trait]
pub trait Accounts: Send + Sync {
    /// Ends every session of the member and drops the cached checks (ACC-39).
    async fn revoke_all_sessions(&self, user_id: &str) -> Result<(), AppError>;

    /// The member id of a restore token, burning it; `None` when unknown, expired or used.
    async fn redeem_restore_token(&self, token: &str) -> Result<Option<String>, AppError>;

    /// Opens a session for the member (restore after deletion, ACC-62).
    async fn start_session(
        &self,
        user_id: &str,
        device: &DeviceInput,
        meta: &ClientMeta,
    ) -> Result<AuthPayload, AppError>;

    /// Deletes the member's identities, sessions and consents on `conn` (the purge, ACC-61).
    async fn purge_member(&self, conn: Conn<'_>, user_id: &str) -> Result<(), AppError>;

    /// A Google ID token.
    async fn verify_google(&self, id_token: &str) -> Result<VerifiedIdentity, AppError>;

    /// Mails a code to an address (ACC-47).
    async fn request_email_otp(
        &self,
        email: &str,
        locale: Locale,
        ip: &str,
    ) -> Result<OtpChallenge, AppError>;

    /// The verified address of an email challenge, burning it.
    async fn verify_email_otp(&self, challenge_id: &str, code: &str) -> Result<String, AppError>;

    /// Whether an identity value is on the ban list (moderation, ACC-72).
    async fn is_banned(&self, q: &BanListQuery) -> Result<bool, AppError>;

    /// The identities of a member, oldest first.
    async fn identities(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Vec<UserIdentity>, AppError>;

    /// The documents the member accepted, oldest first (the data export).
    async fn consents(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<UserConsent>, AppError>;

    /// The ids of the members with an identity of this provider subject (admin search).
    async fn user_ids_by_subject(
        &self,
        conn: Conn<'_>,
        subject: &str,
    ) -> Result<Vec<String>, AppError>;

    /// The member's live sessions, most recently used first (admin detail).
    async fn active_sessions(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Vec<UserSession>, AppError>;

    /// The identity of a provider subject, or `None`.
    async fn identity_by_subject(
        &self,
        conn: Conn<'_>,
        provider: &str,
        subject: &str,
    ) -> Result<Option<UserIdentity>, AppError>;

    /// Adds an identity; `IDENTITY_IN_USE` on a unique violation.
    async fn create_identity(&self, conn: Conn<'_>, identity: UserIdentity)
    -> Result<(), AppError>;

    /// Serialises identity changes of one member until the transaction ends.
    async fn lock_identities(&self, conn: Conn<'_>, user_id: &str) -> Result<(), AppError>;

    /// Removes one identity.
    async fn delete_identity(&self, conn: Conn<'_>, id: &str) -> Result<(), AppError>;

    /// Upserts the EMAIL identity; the previous identity email, empty when none.
    async fn set_email_identity(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        email: &str,
        now: DateTime<Utc>,
    ) -> Result<String, AppError>;

    /// Another member's identity holds the address.
    async fn email_taken(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        email: &str,
    ) -> Result<bool, AppError>;
}
