//! The documents stored in `report_snapshots` (SAF-34): what one filing keeps, as JSON.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// An object kept as evidence: the evidence copy when `copied`, else the original.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceObject {
    pub key: String,
    pub bucket: String,
    pub copied: bool,
}

/// A photo of the profile snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSnapshotPhoto {
    #[serde(flatten)]
    pub object: EvidenceObject,
    pub photo_id: String,
    pub position: i32,
    pub moderation_status: String,
}

/// The member name and gallery at filing time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileSnapshot {
    pub first_name: Option<String>,
    pub photos: Vec<ProfileSnapshotPhoto>,
}

/// A message of the chat snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSnapshotMessage {
    pub id: String,
    pub sender_id: String,
    pub kind: String,
    pub text: Option<String>,
    pub created_at: DateTime<Utc>,
    pub photo_status: Option<String>,
    pub photo: Option<EvidenceObject>,
    pub unsent_at: Option<DateTime<Utc>>,
}

/// The last messages of a conversation (SAF-12).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSnapshot {
    pub conversation_id: String,
    pub purged: bool,
    pub messages: Vec<ChatSnapshotMessage>,
}
