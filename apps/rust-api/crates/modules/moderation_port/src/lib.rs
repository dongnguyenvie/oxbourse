//! `oxb_mod_moderation_port`: what other modules may use of the moderation module: event topics and payloads
//! (ENG-583). A consumer never depends on `oxb_mod_moderation`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Topic `moderation.actionTaken`.
pub const ACTION_TAKEN: &str = "moderation.actionTaken";

/// The payload of `moderation.actionTaken`. Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionTaken {
    pub action_id: String,
    pub user_id: String,
    /// `WARN`, `SUSPEND`, `BAN` or `RESTORE`.
    pub r#type: String,
    pub reason: String,
    pub expires_at: Option<DateTime<Utc>>,
}
