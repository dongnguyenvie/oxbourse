//! Constants and the session event of the realtime module (no IO).

pub mod errors;

use serde::Deserialize;

/// The queue lane of this module's listeners (ENG-476).
pub const LANE: &str = "realtime";

/// The close reason of a socket whose session ended.
pub const SESSION_ENDED_REASON: &str = "session ended";

/// Moderation action types that end a session (the action of `moderation.actionTaken`).
pub const ACTION_SUSPEND: &str = "SUSPEND";
pub const ACTION_BAN: &str = "BAN";

/// The part of the auth, users and moderation events this module reads.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionEnded {
    #[serde(default)]
    pub user_id: String,
    /// `moderation.actionTaken` only.
    #[serde(default, rename = "type")]
    pub kind: String,
    /// Set by `auth.signedOut`: only that session's sockets close.
    #[serde(default)]
    pub session_id: String,
}
