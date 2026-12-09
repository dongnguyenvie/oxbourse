//! The objects several operations answer.

use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, FieldError};
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::{ConversationView, MemberSummary as MemberView, MessageView};

fn kind_schema() -> utoipa::openapi::Object {
    use utoipa::openapi::{ObjectBuilder, Type};
    ObjectBuilder::new()
        .schema_type(Type::String)
        .enum_values(Some(["TEXT", "PHOTO"]))
        .build()
}

fn status_schema() -> utoipa::openapi::Object {
    use utoipa::openapi::{ObjectBuilder, Type};
    ObjectBuilder::new()
        .schema_type(utoipa::openapi::schema::SchemaType::Array(vec![
            Type::String,
            Type::Null,
        ]))
        .enum_values(Some(["SENDING", "SENT", "READ"]))
        .build()
}

// The other member of a conversation.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemberSummary {
    #[schema(format = Uuid)]
    id: String,
    #[schema(required = true)]
    name: Option<String>,
    #[schema(required = true)]
    photo_url: Option<String>,
}

impl From<MemberView> for MemberSummary {
    fn from(m: MemberView) -> Self {
        Self {
            id: m.id,
            name: m.name,
            photo_url: m.photo_url,
        }
    }
}

// A chat message as the caller sees it.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatMessage {
    id: String,
    conversation_id: String,
    sender_id: String,
    /// TEXT or PHOTO
    #[schema(schema_with = kind_schema)]
    kind: String,
    /// Null once unsent, and for a photo
    #[schema(required = true)]
    text: Option<String>,
    /// Short-lived signed URL; null for a text, an unsent message or a photo not yet approved
    #[schema(required = true)]
    photo_url: Option<String>,
    /// Set once the sender unsent the message (CHA-92)
    #[schema(required = true)]
    unsent_at: Option<DateTime<Utc>>,
    /// The sender can unsend until then (CHA-90); null for others' and unsent messages
    #[schema(required = true)]
    unsendable_until: Option<DateTime<Utc>>,
    /// Whether the caller sent it
    mine: bool,
    /// Own messages only: SENDING while a photo is checked, SENT, READ (CHA-14)
    #[schema(required = true, schema_with = status_schema, nullable = true)]
    status: Option<String>,
    client_message_id: String,
    created_at: DateTime<Utc>,
}

impl From<MessageView> for ChatMessage {
    fn from(m: MessageView) -> Self {
        Self {
            id: m.id,
            conversation_id: m.conversation_id,
            sender_id: m.sender_id,
            kind: m.kind,
            text: m.text,
            photo_url: m.photo_url,
            unsent_at: m.unsent_at,
            unsendable_until: m.unsendable_until,
            mine: m.mine,
            status: m.status,
            client_message_id: m.client_message_id,
            created_at: m.created_at,
        }
    }
}

// A conversation of the caller.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatConversation {
    id: String,
    other_user_id: String,
    other: MemberSummary,
    #[schema(required = true, nullable = false)]
    last_message: Option<ChatMessage>,
    #[schema(required = true)]
    last_message_at: Option<DateTime<Utc>>,
    /// Messages from the other member after the caller's read mark (CHA-16)
    #[schema(format = Int64)]
    unread_count: i64,
    /// The other member's read mark (CHA-17)
    #[schema(required = true)]
    other_last_read_message_id: Option<String>,
    created_at: DateTime<Utc>,
}

impl From<ConversationView> for ChatConversation {
    fn from(c: ConversationView) -> Self {
        Self {
            id: c.id,
            other_user_id: c.other_user_id,
            other: c.other.into(),
            last_message: c.last_message.map(Into::into),
            last_message_at: c.last_message_at,
            unread_count: c.unread_count,
            other_last_read_message_id: c.other_last_read_message_id,
            created_at: c.created_at,
        }
    }
}

/// A 422 on one field.
pub fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

/// Refuses a malformed `format: uuid` value.
pub fn check_uuid(location: &str, value: &str) -> Result<(), AppError> {
    if oxb_kernel_core::ids::valid(value) {
        Ok(())
    } else {
        Err(invalid(location, "expected string to be RFC 9562 UUID"))
    }
}

/// Refuses a `first` outside 1..=100.
pub fn check_first(first: Option<i64>, default: i64) -> Result<i64, AppError> {
    match first {
        None => Ok(default),
        Some(n) if (1..=100).contains(&n) => Ok(n),
        Some(_) => Err(invalid("query.first", "expected number between 1 and 100")),
    }
}
