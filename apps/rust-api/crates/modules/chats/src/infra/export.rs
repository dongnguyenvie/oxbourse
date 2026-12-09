//! The data export query.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};

use super::store::{PgChats, rows};
use crate::app::{ExportMessage, ExportStore};

#[async_trait]
impl ExportStore for PgChats {
    async fn export(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<ExportMessage>, DbError> {
        let found = rows::<(
            String,
            String,
            String,
            String,
            Option<String>,
            DateTime<Utc>,
        )>(
            conn,
            sqlx::query_as(
                "SELECT m.id::text, m.conversation_id::text, \
                        (CASE WHEN c.user_low_id = m.sender_id THEN c.user_high_id \
                              ELSE c.user_low_id END)::text, \
                        m.kind, m.text, m.created_at \
                 FROM messages m JOIN conversations c ON c.id = m.conversation_id \
                 WHERE m.sender_id = $1::uuid AND m.deleted_at IS NULL AND m.unsent_at IS NULL \
                 ORDER BY m.created_at ASC",
            )
            .bind(user_id),
        )
        .await?;
        Ok(found
            .into_iter()
            .map(
                |(id, conversation_id, recipient_id, kind, text, sent_at)| ExportMessage {
                    text: if kind == "TEXT" { text } else { None },
                    id,
                    conversation_id,
                    recipient_id,
                    kind,
                    sent_at,
                },
            )
            .collect())
    }
}
