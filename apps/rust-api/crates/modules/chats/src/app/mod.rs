//! The use cases of the chats module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared here, so a use case never
//! sees sqlx.

mod admin_counts;
mod chats_retention;
mod conversation;
mod conversations;
mod create_chat_photo_upload;
mod create_conversation;
mod export;
mod is_viewing;
mod mark_conversation_read;
mod messages;
mod provider;
mod publish_conversation_opened;
mod publish_message_sent;
mod publish_photo_pending;
mod rate_limits;
mod reader;
mod send_message;
mod set_conversation_viewing;
mod set_typing;
mod unread_summary;
mod unsend_message;
mod views;

#[cfg(test)]
pub(crate) mod testing;

pub use admin_counts::{ChatStats, CountsStore};
pub use chats_retention::RetentionStore;
pub use create_chat_photo_upload::{ChatUploadSlot, CreateChatPhotoUploadInput};
pub use export::{ExportMessage, ExportStore};
pub use mark_conversation_read::ReadReceipt;
pub use messages::{MessagePage, MessagesInput};
pub use provider::ChatsProvider;
pub use send_message::SendMessageInput;
pub use set_typing::TypingChange;
pub use unread_summary::{UnreadCounts, unread_counts};
pub use views::{ConversationView, MemberSummary, MessageView};

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_cache::Cache;
use oxb_infra_events::Publisher;
use oxb_infra_observability::Analytics;
use oxb_infra_ratelimit::Limiter;
use oxb_kernel_core::enums::FileFeatureType;
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Conn, Db, DbError};
use oxb_kernel_http::{GuardState, Guards};

use crate::domain::{ConversationRow, Member, Message};

/// A page of messages asked of the repository.
#[derive(Debug, Clone)]
pub struct MessageQuery {
    pub conversation_id: String,
    pub viewer_id: String,
    /// Messages older than this id, newest first.
    pub before: Option<String>,
    /// Messages newer than this id, oldest first.
    pub after: Option<String>,
    pub limit: i64,
}

/// Unread messages of one sender in one conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadRow {
    pub conversation_id: String,
    pub sender_id: String,
    pub count: i64,
}

/// The tables `conversations`, `conversation_members` and `messages`. `conn` is the pool or the
/// open transaction.
#[async_trait]
pub trait Repository: RetentionStore + ExportStore + CountsStore + Send + Sync {
    async fn conversation(
        &self,
        conn: Conn<'_>,
        id: &str,
    ) -> Result<Option<ConversationRow>, DbError>;
    /// The conversation of a pair (`low` < `high`), closed or not.
    async fn conversation_id_of_pair(
        &self,
        conn: Conn<'_>,
        low: &str,
        high: &str,
    ) -> Result<Option<String>, DbError>;
    /// Open conversations of the member with a message, latest first, after the keyset.
    async fn list_conversations(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        after: Option<(DateTime<Utc>, String)>,
        limit: i64,
    ) -> Result<Vec<ConversationRow>, DbError>;
    /// The live messages among `ids`.
    async fn messages_by_id(
        &self,
        conn: Conn<'_>,
        ids: &[String],
    ) -> Result<HashMap<String, Message>, DbError>;
    async fn unread_rows(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        conversation_ids: Option<&[String]>,
    ) -> Result<Vec<UnreadRow>, DbError>;
    async fn list_messages(
        &self,
        conn: Conn<'_>,
        q: &MessageQuery,
    ) -> Result<Vec<Message>, DbError>;
    /// A live message.
    async fn message(&self, conn: Conn<'_>, id: &str) -> Result<Option<Message>, DbError>;
    async fn message_by_client_id(
        &self,
        conn: Conn<'_>,
        sender_id: &str,
        client_message_id: &str,
    ) -> Result<Option<Message>, DbError>;
    /// Inserts the message and, with `bump`, moves the conversation's last message to it; false when
    /// `(sender, clientMessageId)` already exists.
    async fn create_message(
        &self,
        conn: Conn<'_>,
        m: &Message,
        bump: bool,
    ) -> Result<bool, DbError>;
    async fn mark_unsent(
        &self,
        conn: Conn<'_>,
        id: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Message>, DbError>;
    /// Creates the conversation of a pair and its two members when absent; the id and whether this
    /// call created it.
    async fn open_for_pair(
        &self,
        conn: Conn<'_>,
        id: &str,
        low: &str,
        high: &str,
        at: DateTime<Utc>,
    ) -> Result<(String, bool), DbError>;
    /// Whether a live message of the conversation is one `viewer_id` may see: their own, or the
    /// other member's text or approved photo (CHA-8).
    async fn visible_message(
        &self,
        conn: Conn<'_>,
        conversation_id: &str,
        message_id: &str,
        viewer_id: &str,
    ) -> Result<bool, DbError>;
    /// Moves the member's read mark to `message_id` when it is further; false otherwise.
    async fn advance_read(
        &self,
        conn: Conn<'_>,
        conversation_id: &str,
        user_id: &str,
        message_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError>;
    /// One member row.
    async fn member(
        &self,
        conn: Conn<'_>,
        conversation_id: &str,
        user_id: &str,
    ) -> Result<Option<Member>, DbError>;
    /// The newest `limit` messages, newest first.
    async fn last_messages(
        &self,
        conn: Conn<'_>,
        conversation_id: &str,
        limit: i64,
    ) -> Result<Vec<Message>, DbError>;
}

/// What chats asks the files module to presign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadRequest {
    pub filename: String,
    pub content_type: String,
    pub size: i64,
    pub feature_type: FileFeatureType,
}

/// A presigned upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadSlot {
    pub file_id: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub expires_at: DateTime<Utc>,
}

/// A confirmed upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadedFile {
    pub id: String,
    pub key: String,
    pub bucket: String,
    pub feature_type: FileFeatureType,
}

/// The files module as chats consumes it; `oxb_app` adapts it in `adapters/chats_files.rs`
/// (ENG-583).
#[async_trait]
pub trait Files: Send + Sync {
    async fn presign(&self, user_id: &str, r: UploadRequest) -> Result<UploadSlot, AppError>;
    async fn confirm(&self, file_id: &str, user_id: &str) -> Result<UploadedFile, AppError>;
    async fn attach(&self, file_id: &str, user_id: &str) -> Result<bool, AppError>;
    async fn release(&self, file_id: &str) -> Result<(), AppError>;
    /// A short-lived GET URL of an uploaded file; none when it cannot be read.
    async fn read_url(&self, file_id: &str, ttl: std::time::Duration) -> Option<String>;
}

/// Block reads of the safety module.
#[async_trait]
pub trait Blocks: Send + Sync {
    /// The subset of `ids` in a block with `viewer`, either way.
    async fn blocked_among(
        &self,
        viewer_id: &str,
        ids: &[String],
    ) -> Result<HashSet<String>, AppError>;
}

/// The part of a member chats shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub status: String,
    pub first_name: Option<String>,
}

/// Member reads of the users module.
#[async_trait]
pub trait Members: Send + Sync {
    async fn chat_members(&self, ids: &[String]) -> Result<HashMap<String, Card>, AppError>;
}

/// First photos of the photos module.
#[async_trait]
pub trait Photos: Send + Sync {
    async fn first_photo_urls(&self, ids: &[String]) -> Result<HashMap<String, String>, AppError>;
}

/// CHA-123, CHA-125: whether a member may open a conversation with another. The default allows
/// everyone but blocked pairs; a product narrows it.
#[async_trait]
pub trait Gate: Send + Sync {
    async fn can_message(&self, from: &str, to: &str) -> Result<bool, AppError>;
}

/// Pushes chat events to a member's sockets, best effort.
#[async_trait]
pub trait Announcer: Send + Sync {
    async fn message_added(&self, user_id: &str, m: &MessageView);
    async fn message_unsent(&self, user_id: &str, m: &MessageView);
    async fn typing_changed(&self, user_id: &str, change: &TypingChange);
    async fn conversation_read(&self, user_id: &str, receipt: &ReadReceipt);
}

/// The providers chats consumes, bound at boot by `oxb_app::modules::chats`.
#[derive(Clone)]
pub struct Consumers {
    pub files: Arc<dyn Files>,
    pub blocks: Arc<dyn Blocks>,
    pub members: Arc<dyn Members>,
    pub photos: Arc<dyn Photos>,
    pub gate: Arc<dyn Gate>,
}

/// What [`UseCases::new`] binds the use cases to.
pub struct Components {
    pub repo: Arc<dyn Repository>,
    pub db: Db,
    pub clock: Arc<dyn Clock>,
    pub cache: Arc<dyn Cache>,
    pub events: Arc<dyn Publisher>,
    pub limiter: Arc<dyn Limiter>,
    pub analytics: Arc<dyn Analytics>,
    pub announcer: Arc<dyn Announcer>,
    pub guards: Arc<Guards>,
    pub consumers: Consumers,
}

/// The use cases of the module on their shared components.
pub struct UseCases {
    repo: Arc<dyn Repository>,
    db: Db,
    clock: Arc<dyn Clock>,
    cache: Arc<dyn Cache>,
    events: Arc<dyn Publisher>,
    limiter: Arc<dyn Limiter>,
    analytics: Arc<dyn Analytics>,
    announcer: Arc<dyn Announcer>,
    guards: Arc<Guards>,
    consumers: Consumers,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(c: Components) -> Self {
        Self {
            repo: c.repo,
            db: c.db,
            clock: c.clock,
            cache: c.cache,
            events: c.events,
            limiter: c.limiter,
            analytics: c.analytics,
            announcer: c.announcer,
            guards: c.guards,
            consumers: c.consumers,
        }
    }
}

/// Gives the `MemberAuth` extractor the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
