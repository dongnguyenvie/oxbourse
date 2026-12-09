//! What the use cases need from storage and from other modules. The repository speaks
//! `oxb_kernel_db::Conn` (the pool or the open transaction) and `DbError`, never a sqlx type. The
//! consumer traits are the ones the push gate needs; `oxb_app` adapts providers to them in
//! `adapters/notifications_<provider>.rs` (ENG-583, ENG-473).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, DbError};
use oxb_mod_users_port::notifications::{MailAudienceMember, MailAudienceQuery, MailMember};

use crate::domain::{Preferences, PushToken};

/// The token a device registers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenWrite {
    pub id: String,
    pub user_id: String,
    pub device_id: String,
    pub token: String,
    pub platform: String,
    pub locale: String,
    pub now: DateTime<Utc>,
}

/// The tables `push_tokens` and `notification_preferences`.
#[async_trait]
pub trait Repository: Send + Sync {
    /// Drops the row holding `token` for another member or device (a token moves).
    async fn free_token(
        &self,
        conn: Conn<'_>,
        token: &str,
        user_id: &str,
        device_id: &str,
    ) -> Result<(), DbError>;

    /// Upserts the token of `(user_id, device_id)` and enables it again.
    async fn upsert_token(&self, conn: Conn<'_>, w: &TokenWrite) -> Result<(), DbError>;

    /// Drops one token of a member.
    async fn delete_token(&self, conn: Conn<'_>, user_id: &str, token: &str)
    -> Result<(), DbError>;

    /// Drops the tokens of a member, of one device when `device_id` is set.
    async fn delete_tokens(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        device_id: Option<&str>,
    ) -> Result<(), DbError>;

    /// Drops the tokens not seen since `before`; returns how many (NTF-10).
    async fn delete_stale_tokens(
        &self,
        conn: Conn<'_>,
        before: DateTime<Utc>,
    ) -> Result<u64, DbError>;

    /// The enabled tokens of a member.
    async fn active_tokens(&self, conn: Conn<'_>, user_id: &str)
    -> Result<Vec<PushToken>, DbError>;

    /// Marks the tokens of dead devices (NTF-10).
    async fn disable_tokens(
        &self,
        conn: Conn<'_>,
        tokens: &[String],
        at: DateTime<Utc>,
    ) -> Result<(), DbError>;

    /// The stored toggles, or `None` when the member never changed them.
    async fn preferences(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Option<Preferences>, DbError>;

    /// Upserts the toggles that are set and stamps `updated_at`.
    async fn save_preferences(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        new_message: Option<bool>,
        now: DateTime<Utc>,
    ) -> Result<(), DbError>;

    /// Drops the toggles of a member.
    async fn delete_preferences(&self, conn: Conn<'_>, user_id: &str) -> Result<(), DbError>;
}

/// What the gate reads of a member (users port `Account`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushAccount {
    pub status: String,
    pub first_name: Option<String>,
    pub locale: String,
    pub purged: bool,
}

/// Members, from the users module.
#[async_trait]
pub trait Accounts: Send + Sync {
    /// The member, or `None` when unknown (or not shown: suspended, banned, deleted).
    async fn account(&self, id: &str) -> Result<Option<PushAccount>, AppError>;

    /// The member's locale for push text, or `None` when unknown.
    async fn locale(&self, id: &str) -> Result<Option<String>, AppError>;
}

/// Blocks, from the safety module.
#[async_trait]
pub trait Blocks: Send + Sync {
    /// The members among `ids` in a block with `viewer_id`, either way.
    async fn blocked_among(
        &self,
        viewer_id: &str,
        ids: &[String],
    ) -> Result<HashSet<String>, AppError>;
}

/// Conversations, from the chats module (withdrawn with the OXB-1 strip; see `NoChats`).
#[async_trait]
pub trait Chats: Send + Sync {
    /// Whether the conversation exists and is not closed; `None` when unknown.
    async fn conversation_open(&self, conversation_id: &str) -> Result<Option<bool>, AppError>;

    /// Whether the member is viewing the conversation now (NTF-2).
    async fn is_viewing(&self, user_id: &str, conversation_id: &str) -> bool;

    /// The member's unread messages: the badge.
    async fn unread_messages(&self, user_id: &str) -> Result<i64, AppError>;
}

/// Members for marketing mail, from the users module.
#[async_trait]
pub trait MailMembers: Send + Sync {
    /// The members among `ids`, keyed by id; an unknown id is missing.
    async fn mail_members(&self, ids: &[String]) -> Result<HashMap<String, MailMember>, AppError>;

    /// The id of the member with this address, ignoring case.
    async fn mail_member_id_by_email(&self, email: &str) -> Result<Option<String>, AppError>;

    /// Up to `limit` members matching `q` with an id above `after_id`, in id order (MKT-8).
    async fn mail_audience(
        &self,
        q: &MailAudienceQuery,
        after_id: &str,
        limit: i64,
    ) -> Result<Vec<MailAudienceMember>, AppError>;
}

/// Staff accounts, from the admin module.
#[async_trait]
pub trait Admins: Send + Sync {
    /// The staff member's email, or `None` when unknown.
    async fn admin_email(&self, admin_id: &str) -> Result<Option<String>, AppError>;
}

/// The providers the module consumes, adapted in `oxb_app`.
pub struct Consumers {
    pub members: Arc<dyn MailMembers>,
    pub accounts: Arc<dyn Accounts>,
    pub blocks: Arc<dyn Blocks>,
    pub chats: Arc<dyn Chats>,
    pub admins: Arc<dyn Admins>,
}
