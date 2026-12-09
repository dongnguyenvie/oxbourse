//! The per-type push toggles of a member (table `notification_preferences`, NTF-13).

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::NotificationType;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preferences {
    pub user_id: String,
    pub new_message: bool,
    pub updated_at: Option<DateTime<Utc>>,
    pub created_at: Option<DateTime<Utc>>,
}

impl Preferences {
    /// The toggles of a member who never changed them: all on.
    pub fn default_for(user_id: &str) -> Self {
        Self {
            user_id: user_id.to_owned(),
            new_message: true,
            updated_at: None,
            created_at: None,
        }
    }

    /// Whether the toggle that governs a notification type is on.
    pub fn enabled(&self, t: NotificationType) -> bool {
        match t {
            NotificationType::NewMessage => self.new_message,
        }
    }
}
