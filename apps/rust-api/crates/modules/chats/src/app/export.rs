use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, DbError};
use serde_json::{Value, json};

use super::ChatsProvider;

/// One message of the export file (`messages.json`, ACC-141), a file format like an event payload;
/// `recipient_id` lets the export name the recipient by first name.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportMessage {
    pub id: String,
    pub conversation_id: String,
    pub recipient_id: String,
    pub kind: String,
    pub text: Option<String>,
    pub sent_at: DateTime<Utc>,
}

impl ExportMessage {
    /// The row of `messages.json` (`recipientId` is left out).
    pub fn row(&self) -> Value {
        json!({
            "id": self.id,
            "conversationId": self.conversation_id,
            "kind": self.kind,
            "text": self.text,
            "sentAt": self.sent_at,
        })
    }
}

/// What the export needs from storage.
#[async_trait]
pub trait ExportStore: Send + Sync {
    /// The messages the member sent that are neither deleted nor unsent, oldest first; only a text
    /// message carries its text.
    async fn export(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<ExportMessage>, DbError>;
}

impl ChatsProvider {
    /// The messages part of the member's data export (ACC-141).
    pub async fn export(&self, user_id: &str) -> Result<Vec<ExportMessage>, AppError> {
        Ok(self.repo.export(self.db.conn(), user_id).await?)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;
    use chrono::Duration;
    use oxb_kernel_core::Clock;

    #[tokio::test]
    async fn export_messages() {
        let Some(h) = Harness::pg() else { return };
        let now = h.clock.now();
        let (lo, hi, cid) = h.pg_pair().await;
        let first = h.pg_say(&cid, &lo, "TEXT", now - Duration::hours(2)).await;
        let photo = h.pg_say(&cid, &lo, "PHOTO", now - Duration::hours(1)).await;
        let theirs = h.pg_say(&cid, &hi, "TEXT", now).await;
        let unsent = h.pg_say(&cid, &lo, "TEXT", now).await;
        let deleted = h.pg_say(&cid, &lo, "TEXT", now).await;
        for (col, id) in [("unsent_at", &unsent.id), ("deleted_at", &deleted.id)] {
            crate::infra::testsql::stamp_message(&h.db, col, id).await;
        }
        let out = h.provider_pg().export(&lo).await.unwrap();
        // own live messages only, oldest first
        assert_eq!(
            out.iter().map(|m| m.id.clone()).collect::<Vec<_>>(),
            vec![first.id.clone(), photo.id.clone()]
        );
        // text only for TEXT, and the recipient is the other member
        assert_eq!(out[0].text.as_deref(), Some("hi"));
        assert_eq!(out[1].text, None, "a photo has no text");
        assert!(
            out.iter()
                .all(|m| m.recipient_id == hi && m.conversation_id == cid)
        );
        // the row leaves the recipient out
        let row = out[0].row();
        assert_eq!(row["id"], first.id);
        assert!(row.get("recipientId").is_none() && row.get("sentAt").is_some());
        // the other member exports theirs
        let other = h.provider_pg().export(&hi).await.unwrap();
        assert_eq!(
            other.iter().map(|m| m.id.clone()).collect::<Vec<_>>(),
            vec![theirs.id]
        );
        assert_eq!(other[0].recipient_id, lo);
    }
}
