//! What the chats module reads of a member.

use serde::{Deserialize, Serialize};

/// What the chats module reads of a member's account: the status that keeps a chat open (CHA-28),
/// the first name and locale shown in a chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMember {
    /// Status.
    pub status: String,
    /// First name.
    pub first_name: Option<String>,
    /// Locale.
    pub locale: String,
}
