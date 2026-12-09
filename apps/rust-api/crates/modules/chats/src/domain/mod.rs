//! Entities and rules of the chats module (no IO).

pub mod errors;
pub mod jobs;

use std::time::Duration;

use chrono::{DateTime, Utc};

/// CHA-6: characters of a text after trimming.
pub const TEXT_MAX: usize = 1000;
/// CHA-7: a chat photo is at most 10 MiB.
pub const PHOTO_MAX_BYTES: i64 = 10 * 1024 * 1024;
pub const CONVERSATIONS_PAGE_SIZE: i64 = 30;
pub const MESSAGES_PAGE_SIZE: i64 = 50;
pub const PAGE_SIZE_MAX: i64 = 100;
/// CHA-20: unread messages are counted up to this many per conversation; clients show `99+`
/// above 99, so the cap changes no badge and bounds the count's cost.
pub const UNREAD_COUNT_CAP: i64 = 100;
/// The lifetime of a signed photo URL.
pub const MEDIA_URL_TTL: Duration = Duration::from_secs(5 * 60);
/// CHA-90: a message can be unsent this long after it was sent.
pub const UNSEND_WINDOW: Duration = Duration::from_secs(15 * 60);

/// CHA-19: typing expires without a refresh.
pub const TYPING_TTL: Duration = Duration::from_secs(5);
/// NTF-2: the client refreshes the viewing marker every half TTL.
pub const VIEWING_TTL: Duration = Duration::from_secs(60);
/// CHA-27: closed conversations are kept this long, then purged.
pub const RETENTION_DAYS: i64 = 180;
/// CHA-93: unsent content is kept this long for evidence, then scrubbed.
pub const UNSENT_RETENTION_DAYS: i64 = 180;
/// The rows one retention run handles per step.
pub const RETENTION_BATCH: i64 = 500;

/// CHA-30, CHA-31, CHA-126: rate limits.
pub const MESSAGES_PER_MINUTE: u32 = 30;
pub const MESSAGES_PER_CONVERSATION_MINUTE: u32 = 20;
pub const MESSAGES_PER_DAY: u32 = 1000;
pub const PHOTOS_PER_HOUR: u32 = 10;
pub const CONVERSATIONS_PER_HOUR: u32 = 30;

/// CHA-7: JPEG, PNG, HEIC, with the extension of the uploaded file.
pub const PHOTO_TYPES: [(&str, &str); 3] = [
    ("image/jpeg", "jpg"),
    ("image/png", "png"),
    ("image/heic", "heic"),
];

/// The file name stem of a chat photo upload.
pub const PHOTO_UPLOAD_NAME: &str = "chat";

/// CHA-28: hidden and paused members keep their chats; suspended ones are out of sight.
pub const OPEN_STATUSES: [&str; 3] = ["ACTIVE", "PAUSED", "HIDDEN"];

/// The extension of a chat photo content type.
pub fn extension_of(content_type: &str) -> Option<&'static str> {
    PHOTO_TYPES
        .iter()
        .find(|(t, _)| *t == content_type)
        .map(|(_, e)| *e)
}

/// Whether a member status keeps its chats reachable (CHA-28).
pub fn is_open(status: &str) -> bool {
    OPEN_STATUSES.contains(&status)
}

/// The lower and the higher of two member ids, the key of a conversation.
pub fn ordered_pair<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if a < b { (a, b) } else { (b, a) }
}

/// One conversation of a pair (table `conversations`).
#[derive(Debug, Clone, PartialEq)]
pub struct Conversation {
    pub id: String,
    pub user_low_id: String,
    pub user_high_id: String,
    pub last_message_at: Option<DateTime<Utc>>,
    pub last_message_id: Option<String>,
    pub created_at: DateTime<Utc>,
    pub closed_at: Option<DateTime<Utc>>,
    pub updated_at: DateTime<Utc>,
}

/// One of the two members of a conversation (table `conversation_members`).
#[derive(Debug, Clone, PartialEq)]
pub struct Member {
    pub conversation_id: String,
    pub user_id: String,
    pub last_read_message_id: Option<String>,
    pub last_read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// A conversation with its members.
#[derive(Debug, Clone, PartialEq)]
pub struct ConversationRow {
    pub conversation: Conversation,
    pub members: Vec<Member>,
}

/// One chat message (table `messages`). Ids are UUID v7, so they sort by time.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    pub sender_id: String,
    /// `TEXT` or `PHOTO`.
    pub kind: String,
    pub text: Option<String>,
    pub photo_file_id: Option<String>,
    pub photo_key: Option<String>,
    pub photo_bucket: Option<String>,
    /// `PENDING`, `APPROVED` or `REJECTED`; null for a text.
    pub photo_status: Option<String>,
    pub client_message_id: String,
    pub created_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
    pub unsent_at: Option<DateTime<Utc>>,
    pub scrubbed_at: Option<DateTime<Utc>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pair_is_ordered() {
        assert_eq!(ordered_pair("b", "a"), ("a", "b"));
        assert_eq!(ordered_pair("a", "b"), ("a", "b"));
    }
}
