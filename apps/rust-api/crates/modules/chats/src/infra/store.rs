//! The `conversations`, `conversation_members` and `messages` repository (ENG-593).

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError};

use crate::app::{MessageQuery, Repository, UnreadRow};
use crate::domain::{Conversation, ConversationRow, Member, Message, UNREAD_COUNT_CAP};

/// Postgres implementation of [`Repository`]. Stateless.
pub struct PgChats;

pub(super) const MESSAGE_COLUMNS: &str = "id::text AS id, conversation_id::text AS conversation_id, \
    sender_id::text AS sender_id, kind, text, photo_file_id::text AS photo_file_id, photo_key, \
    photo_bucket, photo_status, client_message_id, created_at, deleted_at, unsent_at, scrubbed_at";

#[derive(sqlx::FromRow)]
pub(super) struct MessageRecord {
    id: String,
    conversation_id: String,
    sender_id: String,
    kind: String,
    text: Option<String>,
    photo_file_id: Option<String>,
    photo_key: Option<String>,
    photo_bucket: Option<String>,
    photo_status: Option<String>,
    client_message_id: String,
    created_at: DateTime<Utc>,
    deleted_at: Option<DateTime<Utc>>,
    unsent_at: Option<DateTime<Utc>>,
    scrubbed_at: Option<DateTime<Utc>>,
}

impl From<MessageRecord> for Message {
    fn from(r: MessageRecord) -> Self {
        Self {
            id: r.id,
            conversation_id: r.conversation_id,
            sender_id: r.sender_id,
            kind: r.kind,
            text: r.text,
            photo_file_id: r.photo_file_id,
            photo_key: r.photo_key,
            photo_bucket: r.photo_bucket,
            photo_status: r.photo_status,
            client_message_id: r.client_message_id,
            created_at: r.created_at,
            deleted_at: r.deleted_at,
            unsent_at: r.unsent_at,
            scrubbed_at: r.scrubbed_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct UnreadRecord {
    conversation_id: String,
    sender_id: String,
    count: i64,
}

pub(super) type QueryAs<'q, T> =
    sqlx::query::QueryAs<'q, sqlx::Postgres, T, sqlx::postgres::PgArguments>;

pub(super) async fn rows<T>(conn: Conn<'_>, q: QueryAs<'_, T>) -> Result<Vec<T>, DbError>
where
    T: for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin,
{
    let mut guard = conn.acquire().await?;
    q.fetch_all(&mut *guard).await.map_err(DbError::from_sqlx)
}

pub(super) async fn first<T>(conn: Conn<'_>, q: QueryAs<'_, T>) -> Result<Option<T>, DbError>
where
    T: for<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> + Send + Unpin,
{
    let mut guard = conn.acquire().await?;
    q.fetch_optional(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)
}

/// A conversation row joined with one of its members.
#[derive(sqlx::FromRow)]
struct JoinedRecord {
    id: String,
    user_low_id: String,
    user_high_id: String,
    last_message_at: Option<DateTime<Utc>>,
    last_message_id: Option<String>,
    created_at: DateTime<Utc>,
    closed_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
    m_user_id: String,
    m_last_read_message_id: Option<String>,
    m_last_read_at: Option<DateTime<Utc>>,
    m_created_at: DateTime<Utc>,
}

const JOINED_COLUMNS: &str = "c.id::text AS id, c.user_low_id::text AS user_low_id, \
    c.user_high_id::text AS user_high_id, c.last_message_at, c.last_message_id::text AS last_message_id, \
    c.created_at, c.closed_at, c.updated_at, m.user_id::text AS m_user_id, \
    m.last_read_message_id::text AS m_last_read_message_id, m.last_read_at AS m_last_read_at, \
    m.created_at AS m_created_at";

/// Groups joined rows into conversations, keeping the order of the first row of each.
fn group(found: Vec<JoinedRecord>) -> Vec<ConversationRow> {
    let mut out: Vec<ConversationRow> = Vec::new();
    for r in found {
        let member = Member {
            conversation_id: r.id.clone(),
            user_id: r.m_user_id,
            last_read_message_id: r.m_last_read_message_id,
            last_read_at: r.m_last_read_at,
            created_at: r.m_created_at,
        };
        match out.last_mut() {
            Some(last) if last.conversation.id == r.id => last.members.push(member),
            _ => out.push(ConversationRow {
                conversation: Conversation {
                    id: r.id,
                    user_low_id: r.user_low_id,
                    user_high_id: r.user_high_id,
                    last_message_at: r.last_message_at,
                    last_message_id: r.last_message_id,
                    created_at: r.created_at,
                    closed_at: r.closed_at,
                    updated_at: r.updated_at,
                },
                members: vec![member],
            }),
        }
    }
    out
}

#[async_trait]
impl Repository for PgChats {
    async fn conversation(
        &self,
        conn: Conn<'_>,
        id: &str,
    ) -> Result<Option<ConversationRow>, DbError> {
        let found = rows::<JoinedRecord>(
            conn,
            sqlx::query_as(&format!(
                "SELECT {JOINED_COLUMNS} FROM conversations c \
                 JOIN conversation_members m ON m.conversation_id = c.id \
                 WHERE c.id = $1::uuid ORDER BY m.user_id"
            ))
            .bind(id),
        )
        .await?;
        Ok(group(found).into_iter().next())
    }

    async fn conversation_id_of_pair(
        &self,
        conn: Conn<'_>,
        low: &str,
        high: &str,
    ) -> Result<Option<String>, DbError> {
        Ok(first::<(String,)>(
            conn,
            sqlx::query_as(
                "SELECT id::text FROM conversations \
                 WHERE user_low_id = $1::uuid AND user_high_id = $2::uuid",
            )
            .bind(low)
            .bind(high),
        )
        .await?
        .map(|(id,)| id))
    }

    async fn list_conversations(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        after: Option<(DateTime<Utc>, String)>,
        limit: i64,
    ) -> Result<Vec<ConversationRow>, DbError> {
        let (at, id) = match after {
            Some((at, id)) => (Some(at), Some(id)),
            None => (None, None),
        };
        let found = rows::<JoinedRecord>(
            conn,
            sqlx::query_as(&format!(
                "WITH page AS ( \
                   SELECT c.id FROM conversations c \
                   WHERE c.id IN (SELECT conversation_id FROM conversation_members WHERE user_id = $1::uuid) \
                     AND c.closed_at IS NULL AND c.last_message_at IS NOT NULL \
                     AND ($2::timestamptz IS NULL OR (c.last_message_at, c.id) < ($2::timestamptz, $3::uuid)) \
                   ORDER BY c.last_message_at DESC, c.id DESC LIMIT $4) \
                 SELECT {JOINED_COLUMNS} FROM conversations c \
                 JOIN page p ON p.id = c.id \
                 JOIN conversation_members m ON m.conversation_id = c.id \
                 ORDER BY c.last_message_at DESC, c.id DESC, m.user_id"
            ))
            .bind(user_id)
            .bind(at)
            .bind(id)
            .bind(limit),
        )
        .await?;
        Ok(group(found))
    }

    async fn messages_by_id(
        &self,
        conn: Conn<'_>,
        ids: &[String],
    ) -> Result<HashMap<String, Message>, DbError> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let found = rows::<MessageRecord>(
            conn,
            sqlx::query_as(&format!(
                "SELECT {MESSAGE_COLUMNS} FROM messages \
                 WHERE id = ANY($1::uuid[]) AND deleted_at IS NULL"
            ))
            .bind(ids),
        )
        .await?;
        Ok(found
            .into_iter()
            .map(|r| (r.id.clone(), Message::from(r)))
            .collect())
    }

    async fn unread_rows(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        conversation_ids: Option<&[String]>,
    ) -> Result<Vec<UnreadRow>, DbError> {
        // One capped, index-bounded scan per conversation with unread messages: the conversation's
        // `last_message_id` (the newest id, CHA-20) skips read ones, and the lateral scan walks
        // `messages_conversation_id_id_idx` from the read mark and stops at the cap. The page
        // variant is its own statement, so its plan always filters on the page ids (ENG-600).
        let page = if conversation_ids.is_some() {
            "AND me.conversation_id = ANY($3::uuid[])"
        } else {
            ""
        };
        let sql = format!(
            "SELECT me.conversation_id::text AS conversation_id, u.sender_id::text AS sender_id, \
                    COUNT(*) AS count \
             FROM conversation_members me \
             JOIN conversations c ON c.id = me.conversation_id AND c.closed_at IS NULL \
              AND c.last_message_id IS NOT NULL \
              AND (me.last_read_message_id IS NULL OR c.last_message_id > me.last_read_message_id) \
             CROSS JOIN LATERAL ( \
               SELECT m.sender_id FROM messages m \
               WHERE m.conversation_id = me.conversation_id \
                 AND m.id > COALESCE(me.last_read_message_id, '00000000-0000-0000-0000-000000000000'::uuid) \
                 AND m.sender_id <> me.user_id \
                 AND m.deleted_at IS NULL AND m.unsent_at IS NULL \
                 AND (m.photo_status IS NULL OR m.photo_status = 'APPROVED') \
               ORDER BY m.id \
               LIMIT $2) u \
             WHERE me.user_id = $1::uuid {page} \
             GROUP BY me.conversation_id, u.sender_id"
        );
        let mut query = sqlx::query_as(&sql).bind(user_id).bind(UNREAD_COUNT_CAP);
        if let Some(ids) = conversation_ids {
            query = query.bind(ids.to_vec());
        }
        let found = rows::<UnreadRecord>(conn, query).await?;
        Ok(found
            .into_iter()
            .map(|r| UnreadRow {
                conversation_id: r.conversation_id,
                sender_id: r.sender_id,
                count: r.count,
            })
            .collect())
    }

    async fn list_messages(
        &self,
        conn: Conn<'_>,
        q: &MessageQuery,
    ) -> Result<Vec<Message>, DbError> {
        let (cmp, order) = if q.after.is_some() {
            ("m.id > $3::uuid", "ASC")
        } else if q.before.is_some() {
            ("m.id < $3::uuid", "DESC")
        } else {
            ("$3::uuid IS NULL", "DESC")
        };
        let cursor = q.after.as_ref().or(q.before.as_ref());
        let found = rows::<MessageRecord>(
            conn,
            sqlx::query_as(&format!(
                "SELECT {MESSAGE_COLUMNS} FROM messages m \
                 WHERE m.conversation_id = $1::uuid AND m.deleted_at IS NULL \
                   AND (m.sender_id = $2::uuid OR m.photo_status IS NULL OR m.photo_status = 'APPROVED') \
                   AND {cmp} \
                 ORDER BY m.id {order} LIMIT $4"
            ))
            .bind(&q.conversation_id)
            .bind(&q.viewer_id)
            .bind(cursor)
            .bind(q.limit),
        )
        .await?;
        Ok(found.into_iter().map(Message::from).collect())
    }

    async fn message(&self, conn: Conn<'_>, id: &str) -> Result<Option<Message>, DbError> {
        Ok(first::<MessageRecord>(
            conn,
            sqlx::query_as(&format!(
                "SELECT {MESSAGE_COLUMNS} FROM messages WHERE id = $1::uuid"
            ))
            .bind(id),
        )
        .await?
        .map(Message::from))
    }

    async fn message_by_client_id(
        &self,
        conn: Conn<'_>,
        sender_id: &str,
        client_message_id: &str,
    ) -> Result<Option<Message>, DbError> {
        Ok(first::<MessageRecord>(
            conn,
            sqlx::query_as(&format!(
                "SELECT {MESSAGE_COLUMNS} FROM messages \
                 WHERE sender_id = $1::uuid AND client_message_id = $2"
            ))
            .bind(sender_id)
            .bind(client_message_id),
        )
        .await?
        .map(Message::from))
    }

    async fn create_message(
        &self,
        conn: Conn<'_>,
        m: &Message,
        bump: bool,
    ) -> Result<bool, DbError> {
        // One statement: the insert (a repeated `clientMessageId` inserts nothing) and, with
        // `bump`, the move of the conversation's last message to it.
        let created = first::<(i64,)>(
            conn,
            sqlx::query_as(
                "WITH ins AS ( \
                   INSERT INTO messages (id, conversation_id, sender_id, kind, text, photo_file_id, \
                     photo_key, photo_bucket, photo_status, client_message_id, created_at) \
                   VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6::uuid, $7, $8, $9, $10, $11) \
                   ON CONFLICT DO NOTHING RETURNING id, created_at), \
                 bump AS ( \
                   UPDATE conversations SET last_message_id = ins.id, \
                     last_message_at = ins.created_at, updated_at = ins.created_at \
                   FROM ins WHERE $12::boolean AND conversations.id = $2::uuid \
                     AND (conversations.last_message_id IS NULL OR conversations.last_message_id < ins.id) \
                   RETURNING conversations.id) \
                 SELECT COUNT(*) FROM ins",
            )
            .bind(&m.id)
            .bind(&m.conversation_id)
            .bind(&m.sender_id)
            .bind(&m.kind)
            .bind(&m.text)
            .bind(&m.photo_file_id)
            .bind(&m.photo_key)
            .bind(&m.photo_bucket)
            .bind(&m.photo_status)
            .bind(&m.client_message_id)
            .bind(m.created_at)
            .bind(bump),
        )
        .await?;
        Ok(created.is_some_and(|(n,)| n > 0))
    }

    async fn mark_unsent(
        &self,
        conn: Conn<'_>,
        id: &str,
        at: DateTime<Utc>,
    ) -> Result<Option<Message>, DbError> {
        Ok(first::<MessageRecord>(
            conn,
            sqlx::query_as(&format!(
                "UPDATE messages SET unsent_at = COALESCE(unsent_at, $2) \
                 WHERE id = $1::uuid AND deleted_at IS NULL RETURNING {MESSAGE_COLUMNS}"
            ))
            .bind(id)
            .bind(at),
        )
        .await?
        .map(Message::from))
    }

    async fn open_for_pair(
        &self,
        conn: Conn<'_>,
        id: &str,
        low: &str,
        high: &str,
        at: DateTime<Utc>,
    ) -> Result<(String, bool), DbError> {
        let row = first::<(String, bool)>(
            conn,
            sqlx::query_as(
                "WITH ins AS ( \
                   INSERT INTO conversations (id, user_low_id, user_high_id, created_at, updated_at) \
                   VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $4) ON CONFLICT DO NOTHING RETURNING id), \
                 cid AS ( \
                   SELECT id FROM ins \
                   UNION ALL \
                   SELECT id FROM conversations WHERE user_low_id = $2::uuid AND user_high_id = $3::uuid), \
                 mem AS ( \
                   INSERT INTO conversation_members (conversation_id, user_id, created_at) \
                   SELECT cid.id, u, $4 FROM cid, unnest(ARRAY[$2::uuid, $3::uuid]) AS u \
                   ON CONFLICT DO NOTHING) \
                 SELECT cid.id::text, EXISTS (SELECT 1 FROM ins) FROM cid LIMIT 1",
            )
            .bind(id)
            .bind(low)
            .bind(high)
            .bind(at),
        )
        .await?;
        row.ok_or_else(|| DbError::from_sqlx(sqlx::Error::RowNotFound))
    }

    async fn visible_message(
        &self,
        conn: Conn<'_>,
        conversation_id: &str,
        message_id: &str,
        viewer_id: &str,
    ) -> Result<bool, DbError> {
        Ok(first::<(i32,)>(
            conn,
            sqlx::query_as(
                "SELECT 1 FROM messages \
                 WHERE id = $1::uuid AND conversation_id = $2::uuid AND deleted_at IS NULL \
                   AND (sender_id = $3::uuid OR photo_status IS NULL OR photo_status = 'APPROVED')",
            )
            .bind(message_id)
            .bind(conversation_id)
            .bind(viewer_id),
        )
        .await?
        .is_some())
    }

    async fn advance_read(
        &self,
        conn: Conn<'_>,
        conversation_id: &str,
        user_id: &str,
        message_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        Ok(first::<(i32,)>(
            conn,
            sqlx::query_as(
                "UPDATE conversation_members SET last_read_message_id = $3::uuid, last_read_at = $4 \
                 WHERE conversation_id = $1::uuid AND user_id = $2::uuid \
                   AND (last_read_message_id IS NULL OR last_read_message_id < $3::uuid) \
                 RETURNING 1",
            )
            .bind(conversation_id)
            .bind(user_id)
            .bind(message_id)
            .bind(at),
        )
        .await?
        .is_some())
    }

    async fn member(
        &self,
        conn: Conn<'_>,
        conversation_id: &str,
        user_id: &str,
    ) -> Result<Option<Member>, DbError> {
        Ok(first::<(
            String,
            String,
            Option<String>,
            Option<DateTime<Utc>>,
            DateTime<Utc>,
        )>(
            conn,
            sqlx::query_as(
                "SELECT conversation_id::text, user_id::text, last_read_message_id::text, \
                        last_read_at, created_at \
                 FROM conversation_members WHERE conversation_id = $1::uuid AND user_id = $2::uuid",
            )
            .bind(conversation_id)
            .bind(user_id),
        )
        .await?
        .map(
            |(conversation_id, user_id, last_read_message_id, last_read_at, created_at)| Member {
                conversation_id,
                user_id,
                last_read_message_id,
                last_read_at,
                created_at,
            },
        ))
    }

    async fn last_messages(
        &self,
        conn: Conn<'_>,
        conversation_id: &str,
        limit: i64,
    ) -> Result<Vec<Message>, DbError> {
        let found = rows::<MessageRecord>(
            conn,
            sqlx::query_as(&format!(
                "SELECT {MESSAGE_COLUMNS} FROM messages WHERE conversation_id = $1::uuid \
                 ORDER BY messages.id DESC LIMIT $2"
            ))
            .bind(conversation_id)
            .bind(limit),
        )
        .await?;
        Ok(found.into_iter().map(Message::from).collect())
    }
}
