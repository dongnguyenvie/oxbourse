//! The admin counts queries.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};

use super::store::{PgChats, first};
use crate::app::{ChatStats, CountsStore};

#[async_trait]
impl CountsStore for PgChats {
    async fn count_messages(
        &self,
        conn: Conn<'_>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<i64, DbError> {
        Ok(first::<(i64,)>(
            conn,
            sqlx::query_as(
                "SELECT COUNT(*) FROM messages WHERE created_at >= $1 AND created_at < $2",
            )
            .bind(start)
            .bind(end),
        )
        .await?
        .map_or(0, |(n,)| n))
    }

    /// Conversations with a message in the window and none before it.
    async fn count_first_messages(
        &self,
        conn: Conn<'_>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<i64, DbError> {
        Ok(first::<(i64,)>(
            conn,
            sqlx::query_as(
                "SELECT COUNT(DISTINCT m.conversation_id) FROM messages m \
                 WHERE m.created_at >= $1 AND m.created_at < $2 \
                   AND NOT EXISTS (SELECT 1 FROM messages earlier \
                                   WHERE earlier.conversation_id = m.conversation_id \
                                     AND earlier.created_at < $1)",
            )
            .bind(start)
            .bind(end),
        )
        .await?
        .map_or(0, |(n,)| n))
    }

    async fn chat_stats(&self, conn: Conn<'_>, user_id: &str) -> Result<ChatStats, DbError> {
        Ok(first::<(i64, i64, i64)>(
            conn,
            sqlx::query_as(
                "SELECT \
                   (SELECT COUNT(*) FROM messages WHERE sender_id = $1::uuid), \
                   (SELECT COUNT(*) FROM conversation_members cm \
                      JOIN conversations c ON c.id = cm.conversation_id \
                     WHERE cm.user_id = $1::uuid AND c.closed_at IS NULL), \
                   (SELECT COUNT(*) FROM conversation_members cm \
                      JOIN conversations c ON c.id = cm.conversation_id \
                     WHERE cm.user_id = $1::uuid AND c.closed_at IS NOT NULL)",
            )
            .bind(user_id),
        )
        .await?
        .map_or_else(ChatStats::default, |(m, o, c)| ChatStats {
            messages_sent: m,
            open_conversations: o,
            closed_conversations: c,
        }))
    }
}
