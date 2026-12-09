//! The retention queries.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};

use super::store::{MESSAGE_COLUMNS, MessageRecord, PgChats, first, rows};
use crate::app::RetentionStore;
use crate::domain::Message;

#[async_trait]
impl RetentionStore for PgChats {
    async fn unsent_to_scrub(
        &self,
        conn: Conn<'_>,
        cutoff: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<Message>, DbError> {
        Ok(rows::<MessageRecord>(
            conn,
            sqlx::query_as(&format!(
                "SELECT {MESSAGE_COLUMNS} FROM messages \
                 WHERE unsent_at < $1 AND scrubbed_at IS NULL LIMIT $2"
            ))
            .bind(cutoff)
            .bind(limit),
        )
        .await?
        .into_iter()
        .map(Message::from)
        .collect())
    }

    async fn scrub_messages(
        &self,
        conn: Conn<'_>,
        ids: &[String],
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        first::<(i32,)>(
            conn,
            sqlx::query_as(
                "WITH scrubbed AS ( \
                   UPDATE messages SET scrubbed_at = $2, text = NULL, photo_file_id = NULL, \
                          photo_key = NULL, photo_bucket = NULL \
                   WHERE id = ANY($1::uuid[]) RETURNING 1) \
                 SELECT 1 FROM scrubbed LIMIT 1",
            )
            .bind(ids.to_vec())
            .bind(at),
        )
        .await?;
        Ok(())
    }

    async fn closed_before(
        &self,
        conn: Conn<'_>,
        cutoff: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<String>, DbError> {
        Ok(rows::<(String,)>(
            conn,
            sqlx::query_as("SELECT id::text FROM conversations WHERE closed_at < $1 LIMIT $2")
                .bind(cutoff)
                .bind(limit),
        )
        .await?
        .into_iter()
        .map(|(id,)| id)
        .collect())
    }

    async fn message_files(
        &self,
        conn: Conn<'_>,
        conversation_ids: &[String],
    ) -> Result<Vec<String>, DbError> {
        Ok(rows::<(String,)>(
            conn,
            sqlx::query_as(
                "SELECT photo_file_id::text FROM messages \
                 WHERE conversation_id = ANY($1::uuid[]) AND photo_file_id IS NOT NULL",
            )
            .bind(conversation_ids.to_vec()),
        )
        .await?
        .into_iter()
        .map(|(id,)| id)
        .collect())
    }

    async fn delete_conversations(&self, conn: Conn<'_>, ids: &[String]) -> Result<(), DbError> {
        first::<(i32,)>(
            conn,
            sqlx::query_as(
                "WITH gone AS (DELETE FROM conversations WHERE id = ANY($1::uuid[]) RETURNING 1) \
                 SELECT 1 FROM gone LIMIT 1",
            )
            .bind(ids.to_vec()),
        )
        .await?;
        Ok(())
    }
}
