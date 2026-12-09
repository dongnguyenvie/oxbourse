//! `oxb_mod_chats_port`: what other modules may use of the chats module: event topics and payloads
//! (ENG-583). A consumer never depends on `oxb_mod_chats`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Topic `chats.conversationOpened`.
pub const CONVERSATION_OPENED: &str = "chats.conversationOpened";

/// The payload of `chats.conversationOpened`: ids, not entities (ENG-483). Delivery is at least
/// once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversationOpened {
    pub conversation_id: String,
    /// The member who called `createConversation`.
    pub opened_by: String,
    /// The other member.
    pub member_id: String,
}

/// Topic `chats.messageSent`.
pub const MESSAGE_SENT: &str = "chats.messageSent";

/// The payload of `chats.messageSent`. Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageSent {
    pub message_id: String,
    pub conversation_id: String,
    pub sender_id: String,
    pub recipient_id: String,
    /// `TEXT` or `PHOTO`.
    pub kind: String,
    /// The push preview: the first 80 characters, null for a photo.
    pub text: Option<String>,
    /// True for the first message of the conversation.
    pub first: bool,
    pub created_at: DateTime<Utc>,
}

/// Topic `chats.photoPending`.
pub const PHOTO_PENDING: &str = "chats.photoPending";

/// The payload of `chats.photoPending`. Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PhotoPending {
    pub message_id: String,
    pub sender_id: String,
    pub storage_key: String,
    pub bucket: String,
}
