//! What the use cases answer.

use chrono::{DateTime, Utc};

/// The other member of a conversation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberSummary {
    pub id: String,
    pub name: Option<String>,
    pub photo_url: Option<String>,
}

/// A message as one viewer sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageView {
    pub id: String,
    pub conversation_id: String,
    pub sender_id: String,
    pub kind: String,
    pub text: Option<String>,
    pub photo_url: Option<String>,
    pub unsent_at: Option<DateTime<Utc>>,
    pub unsendable_until: Option<DateTime<Utc>>,
    pub mine: bool,
    /// Own messages only: `SENDING`, `SENT` or `READ`.
    pub status: Option<String>,
    pub client_message_id: String,
    pub created_at: DateTime<Utc>,
}

/// A conversation as one member sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConversationView {
    pub id: String,
    pub other_user_id: String,
    pub other: MemberSummary,
    pub last_message: Option<MessageView>,
    pub last_message_at: Option<DateTime<Utc>>,
    pub unread_count: i64,
    pub other_last_read_message_id: Option<String>,
    pub created_at: DateTime<Utc>,
}
