//! The realtime events of chats: their payloads for the catalog of `GET /v1/realtime` and the
//! announcer that pushes them to a member's sockets (CHA-13, CHA-92).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_infra_realtime::{Envelope, Sender};
use oxb_mod_realtime_port::{Event, Source};
use serde::Serialize;
use utoipa::ToSchema;

use super::schemas::ChatMessage;
use crate::app::{Announcer, MessageView, ReadReceipt, TypingChange};

/// Envelope `type` of a new message.
pub const MESSAGE_ADDED: &str = "messageAdded";
/// Envelope `type` of an unsent message.
pub const MESSAGE_UNSENT: &str = "messageUnsent";
/// Envelope `type` of a typing change.
pub const TYPING_CHANGED: &str = "typingChanged";
/// Envelope `type` of a read receipt (CHA-17).
pub const CONVERSATION_READ: &str = "conversationRead";

// The `data` of `messageAdded` and `messageUnsent`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChatMessageData {
    message: ChatMessage,
}

// The `data` of `typingChanged`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatTypingData {
    conversation_id: String,
    user_id: String,
    is_typing: bool,
}

// A member's read mark in a conversation.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatReadReceipt {
    conversation_id: String,
    user_id: String,
    #[schema(required = true)]
    last_read_message_id: Option<String>,
    #[schema(required = true)]
    last_read_at: Option<DateTime<Utc>>,
}

impl From<&ReadReceipt> for ChatReadReceipt {
    fn from(r: &ReadReceipt) -> Self {
        Self {
            conversation_id: r.conversation_id.clone(),
            user_id: r.user_id.clone(),
            last_read_message_id: r.last_read_message_id.clone(),
            last_read_at: r.last_read_at,
        }
    }
}

impl From<ReadReceipt> for ChatReadReceipt {
    fn from(r: ReadReceipt) -> Self {
        Self::from(&r)
    }
}

// The `data` of `conversationRead`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChatReadData {
    receipt: ChatReadReceipt,
}

/// The realtime catalog entries of chats (`oxb_mod_realtime::Providers`).
pub struct ChatsRealtime;

impl Source for ChatsRealtime {
    fn realtime_events(&self) -> Vec<Event> {
        vec![
            Event::payload::<ChatMessageData>(
                MESSAGE_ADDED,
                "ChatMessageAddedEvent",
                "CHA-13: a new message in one of the member's conversations, the member's own sends included (other devices).",
            ),
            Event::payload::<ChatMessageData>(
                MESSAGE_UNSENT,
                "ChatMessageUnsentEvent",
                "CHA-92: a message was unsent; the placeholder replaces it by id.",
            ),
            Event::payload::<ChatTypingData>(
                TYPING_CHANGED,
                "ChatTypingChangedEvent",
                "CHA-19: the other member's typing state in a conversation; typing expires after 5 s without a refresh.",
            ),
            Event::payload::<ChatReadData>(
                CONVERSATION_READ,
                "ChatConversationReadEvent",
                "CHA-17: a read receipt, the member's own included (other devices).",
            ),
        ]
    }
}

/// Pushes chat events through the realtime hub, best effort: a failure is logged.
pub struct HubAnnouncer {
    sender: Arc<dyn Sender>,
}

impl HubAnnouncer {
    pub fn new(sender: Arc<dyn Sender>) -> Self {
        Self { sender }
    }

    async fn send(&self, user_id: &str, kind: &str, m: &MessageView) {
        let data = ChatMessageData {
            message: ChatMessage::from(m.clone()),
        };
        self.push(user_id, kind, &data).await;
    }

    async fn push<T: Serialize>(&self, user_id: &str, kind: &str, data: &T) {
        let envelope = match Envelope::new(kind, data) {
            Ok(e) => e,
            Err(e) => {
                tracing::warn!(error = %e, kind, "chats: realtime event not encoded");
                return;
            }
        };
        if let Err(e) = self.sender.send_to_user(user_id, &envelope).await {
            tracing::warn!(error = %e, kind, "chats: realtime event not sent");
        }
    }
}

#[async_trait]
impl Announcer for HubAnnouncer {
    async fn message_added(&self, user_id: &str, m: &MessageView) {
        self.send(user_id, MESSAGE_ADDED, m).await;
    }

    async fn message_unsent(&self, user_id: &str, m: &MessageView) {
        self.send(user_id, MESSAGE_UNSENT, m).await;
    }

    async fn typing_changed(&self, user_id: &str, change: &TypingChange) {
        let data = ChatTypingData {
            conversation_id: change.conversation_id.clone(),
            user_id: change.user_id.clone(),
            is_typing: change.is_typing,
        };
        self.push(user_id, TYPING_CHANGED, &data).await;
    }

    async fn conversation_read(&self, user_id: &str, receipt: &ReadReceipt) {
        let data = ChatReadData {
            receipt: receipt.into(),
        };
        self.push(user_id, CONVERSATION_READ, &data).await;
    }
}
