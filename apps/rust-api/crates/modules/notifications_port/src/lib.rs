//! `oxb_mod_notifications_port`: what other modules may use of the notifications module: the push
//! request they send and its categories (NTF-1, ENG-583). A sender never depends on
//! `oxb_mod_notifications`; it declares the trait it needs in its own crate and `oxb_app` adapts
//! `oxb_mod_notifications::NotificationsProvider` to it.

#![deny(missing_docs)]
use std::time::Duration;

/// The category of a push (`NotificationType` of `packages/core`): it picks the preference that
/// governs it, the quiet rules, the text and the deep link.
pub use oxb_kernel_core::enums::NotificationType;

/// The safety cap of a message preview in a push.
pub const PREVIEW_MAX: usize = 80;

/// One push another module asks for. Whether it is still wanted (preferences, blocks, presence,
/// account status) is decided when the job runs, not when it is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushRequest {
    /// Kind.
    pub kind: NotificationType,
    /// Recipient id.
    pub recipient_id: String,
    /// Actor id.
    pub actor_id: String,
    /// The conversation a `new_message` push is about; empty otherwise.
    pub conversation_id: String,
    /// The preview, already cut to [`PREVIEW_MAX`] with [`preview`]; empty for a photo.
    pub text: String,
    /// Keeps a retried event from adding a second waiting job, e.g. `message-<messageId>`.
    pub dedupe_id: String,
    /// Runs the job later; `None` is now.
    pub delay: Option<Duration>,
}

/// The first [`PREVIEW_MAX`] characters of a message.
pub fn preview(text: &str) -> String {
    text.chars().take(PREVIEW_MAX).collect()
}
