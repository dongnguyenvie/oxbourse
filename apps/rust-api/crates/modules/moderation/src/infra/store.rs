//! The sqlx implementation of [`Repository`]. Stateless: every method takes the [`Conn`] to run on.

use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_db::{Conn, DbError, first};
use sqlx::postgres::{PgArguments, PgRow};
use sqlx::query::{Query, QueryAs};

use crate::app::Repository;
use crate::domain::{Action, Appeal, BanEntry, ClaimRow};

/// The repository of the module's tables.
pub struct PgStore;

#[derive(sqlx::FromRow)]
struct ActionRow {
    id: String,
    user_id: String,
    r#type: String,
    reason: String,
    note: String,
    expires_at: Option<DateTime<Utc>>,
    actor_id: Option<String>,
    report_id: Option<String>,
    acknowledged_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

impl From<ActionRow> for Action {
    fn from(r: ActionRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            r#type: r.r#type,
            reason: r.reason,
            note: r.note,
            expires_at: r.expires_at,
            actor_id: r.actor_id,
            report_id: r.report_id,
            acknowledged_at: r.acknowledged_at,
            created_at: r.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct BanRow {
    id: String,
    kind: String,
    value_hash: String,
    reason: String,
    note: Option<String>,
    user_id: Option<String>,
    action_id: Option<String>,
    actor_id: Option<String>,
    created_at: DateTime<Utc>,
}

impl From<BanRow> for BanEntry {
    fn from(r: BanRow) -> Self {
        Self {
            id: r.id,
            kind: r.kind,
            value_hash: r.value_hash,
            reason: r.reason,
            note: r.note,
            user_id: r.user_id,
            action_id: r.action_id,
            actor_id: r.actor_id,
            created_at: r.created_at,
        }
    }
}

#[derive(sqlx::FromRow)]
struct AppealRow {
    id: String,
    user_id: String,
    action_id: String,
    sanction_type: String,
    message: String,
    locale: String,
    status: String,
    note: Option<String>,
    decided_by_id: Option<String>,
    decided_at: Option<DateTime<Utc>>,
    ip: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<AppealRow> for Appeal {
    fn from(r: AppealRow) -> Self {
        Self {
            id: r.id,
            user_id: r.user_id,
            action_id: r.action_id,
            sanction_type: r.sanction_type,
            message: r.message,
            locale: r.locale,
            status: r.status,
            note: r.note,
            decided_by_id: r.decided_by_id,
            decided_at: r.decided_at,
            ip: r.ip,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

const APPEAL_COLUMNS: &str = "id::text, user_id::text, action_id::text, sanction_type, message, \
     locale, status, note, decided_by_id::text, decided_at, ip, created_at, updated_at";

const ACTION_COLUMNS: &str = "id::text, user_id::text, type, reason, note, expires_at, \
     actor_id::text, report_id::text, acknowledged_at, created_at";
const BAN_COLUMNS: &str = "id::text, kind, value_hash, reason, note, user_id::text, \
     action_id::text, actor_id::text, created_at";

async fn exec(conn: Conn<'_>, q: Query<'_, sqlx::Postgres, PgArguments>) -> Result<u64, DbError> {
    let mut guard = conn.acquire().await?;
    Ok(q.execute(&mut *guard)
        .await
        .map_err(DbError::from_sqlx)?
        .rows_affected())
}

async fn all<'q, T>(
    conn: Conn<'_>,
    q: QueryAs<'q, sqlx::Postgres, T, PgArguments>,
) -> Result<Vec<T>, DbError>
where
    T: for<'r> sqlx::FromRow<'r, PgRow> + Send + Unpin,
{
    let mut guard = conn.acquire().await?;
    q.fetch_all(&mut *guard).await.map_err(DbError::from_sqlx)
}

#[derive(sqlx::FromRow)]
struct ClaimDbRow {
    item_id: String,
    moderator_id: String,
    created_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

async fn count(
    conn: Conn<'_>,
    q: QueryAs<'_, sqlx::Postgres, (i64,), PgArguments>,
) -> Result<i64, DbError> {
    let mut guard = conn.acquire().await?;
    let (n,) = q.fetch_one(&mut *guard).await.map_err(DbError::from_sqlx)?;
    Ok(n)
}

#[async_trait]
impl Repository for PgStore {
    async fn create_action(&self, conn: Conn<'_>, a: &Action) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "INSERT INTO moderation_actions (id, user_id, type, reason, note, expires_at, \
                 actor_id, report_id, acknowledged_at, created_at) \
                 VALUES ($1::uuid, $2::uuid, $3, $4, $5, $6, $7::uuid, $8::uuid, $9, $10)",
            )
            .bind(&a.id)
            .bind(&a.user_id)
            .bind(&a.r#type)
            .bind(&a.reason)
            .bind(&a.note)
            .bind(a.expires_at)
            .bind(&a.actor_id)
            .bind(&a.report_id)
            .bind(a.acknowledged_at)
            .bind(a.created_at),
        )
        .await?;
        Ok(())
    }

    async fn actions_of(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<Action>, DbError> {
        let sql = format!(
            "SELECT {ACTION_COLUMNS} FROM moderation_actions WHERE user_id = $1::uuid \
             ORDER BY created_at DESC LIMIT $2"
        );
        let rows: Vec<ActionRow> =
            all(conn, sqlx::query_as(&sql).bind(user_id).bind(limit)).await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn notices(&self, conn: Conn<'_>, user_id: &str) -> Result<Vec<Action>, DbError> {
        let sql = format!(
            "SELECT {ACTION_COLUMNS} FROM moderation_actions WHERE user_id = $1::uuid \
             AND type = 'WARN' AND acknowledged_at IS NULL ORDER BY created_at ASC"
        );
        let rows: Vec<ActionRow> = all(conn, sqlx::query_as(&sql).bind(user_id)).await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn acknowledge(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        action_id: &str,
        at: DateTime<Utc>,
    ) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "UPDATE moderation_actions SET acknowledged_at = $3 WHERE id = $2::uuid \
                 AND user_id = $1::uuid AND type = 'WARN' AND acknowledged_at IS NULL",
            )
            .bind(user_id)
            .bind(action_id)
            .bind(at),
        )
        .await?;
        Ok(())
    }

    async fn latest_suspend_id(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<Option<String>, DbError> {
        Ok(first(
            conn,
            sqlx::query_as::<_, (String,)>(
                "SELECT id::text FROM moderation_actions WHERE user_id = $1::uuid \
                 AND type = 'SUSPEND' ORDER BY created_at DESC LIMIT 1",
            )
            .bind(user_id),
        )
        .await?
        .map(|r| r.0))
    }

    async fn banned_between(
        &self,
        conn: Conn<'_>,
        start: DateTime<Utc>,
        end: DateTime<Utc>,
    ) -> Result<Vec<String>, DbError> {
        Ok(all(
            conn,
            sqlx::query_as::<_, (String,)>(
                "SELECT user_id::text FROM moderation_actions WHERE type = 'BAN' \
                 AND created_at >= $1 AND created_at < $2",
            )
            .bind(start)
            .bind(end),
        )
        .await?
        .into_iter()
        .map(|r| r.0)
        .collect())
    }

    async fn insert_ban_entries(&self, conn: Conn<'_>, rows: &[BanEntry]) -> Result<u64, DbError> {
        let mut guard = conn.acquire().await?;
        let mut n = 0;
        for r in rows {
            n += sqlx::query(
                "INSERT INTO ban_entries (id, kind, value_hash, reason, note, user_id, \
                 action_id, actor_id, created_at) \
                 VALUES ($1::uuid, $2, $3, $4, $5, $6::uuid, $7::uuid, $8::uuid, $9) \
                 ON CONFLICT DO NOTHING",
            )
            .bind(&r.id)
            .bind(&r.kind)
            .bind(&r.value_hash)
            .bind(&r.reason)
            .bind(&r.note)
            .bind(&r.user_id)
            .bind(&r.action_id)
            .bind(&r.actor_id)
            .bind(r.created_at)
            .execute(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?
            .rows_affected();
        }
        Ok(n)
    }

    async fn delete_ban_entries_of_bans(
        &self,
        conn: Conn<'_>,
        user_id: &str,
    ) -> Result<u64, DbError> {
        exec(
            conn,
            sqlx::query(
                "DELETE FROM ban_entries WHERE user_id = $1::uuid AND action_id IS NOT NULL \
                 AND reason <> $2 AND action_id IN \
                 (SELECT id FROM moderation_actions WHERE type = 'BAN')",
            )
            .bind(user_id)
            .bind(crate::domain::UNAPPEALABLE_REASON),
        )
        .await
    }

    async fn find_ban_entry(
        &self,
        conn: Conn<'_>,
        hashes: &[String],
    ) -> Result<Option<BanEntry>, DbError> {
        let sql = format!(
            "SELECT {BAN_COLUMNS} FROM ban_entries WHERE value_hash = ANY($1) \
             ORDER BY created_at ASC LIMIT 1"
        );
        Ok(first(
            conn,
            sqlx::query_as::<_, BanRow>(&sql).bind(hashes.to_vec()),
        )
        .await?
        .map(Into::into))
    }

    async fn ban_entries(
        &self,
        conn: Conn<'_>,
        after: Option<(DateTime<Utc>, String)>,
        limit: i64,
    ) -> Result<Vec<BanEntry>, DbError> {
        let rows: Vec<BanRow> = match after {
            Some((at, id)) => {
                let sql = format!(
                    "SELECT {BAN_COLUMNS} FROM ban_entries \
                     WHERE (ban_entries.created_at, ban_entries.id) < ($1, $2::uuid) \
                     ORDER BY ban_entries.created_at DESC, ban_entries.id DESC LIMIT $3"
                );
                all(conn, sqlx::query_as(&sql).bind(at).bind(id).bind(limit)).await?
            }
            None => {
                let sql = format!(
                    "SELECT {BAN_COLUMNS} FROM ban_entries \
                     ORDER BY ban_entries.created_at DESC, ban_entries.id DESC LIMIT $1"
                );
                all(conn, sqlx::query_as(&sql).bind(limit)).await?
            }
        };
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn ban_entry_by_hash(
        &self,
        conn: Conn<'_>,
        hash: &str,
    ) -> Result<Option<BanEntry>, DbError> {
        let sql = format!("SELECT {BAN_COLUMNS} FROM ban_entries WHERE value_hash = $1");
        Ok(first(conn, sqlx::query_as::<_, BanRow>(&sql).bind(hash))
            .await?
            .map(Into::into))
    }

    async fn ban_entry_by_id(&self, conn: Conn<'_>, id: &str) -> Result<Option<BanEntry>, DbError> {
        let sql = format!("SELECT {BAN_COLUMNS} FROM ban_entries WHERE id = $1::uuid");
        Ok(first(conn, sqlx::query_as::<_, BanRow>(&sql).bind(id))
            .await?
            .map(Into::into))
    }

    async fn delete_ban_entry(&self, conn: Conn<'_>, id: &str) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query("DELETE FROM ban_entries WHERE id = $1::uuid").bind(id),
        )
        .await?;
        Ok(())
    }

    async fn action_by_id(&self, conn: Conn<'_>, id: &str) -> Result<Option<Action>, DbError> {
        let sql = format!("SELECT {ACTION_COLUMNS} FROM moderation_actions WHERE id = $1::uuid");
        Ok(first(conn, sqlx::query_as::<_, ActionRow>(&sql).bind(id))
            .await?
            .map(Into::into))
    }

    async fn actions_by_id(&self, conn: Conn<'_>, ids: &[String]) -> Result<Vec<Action>, DbError> {
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        let sql =
            format!("SELECT {ACTION_COLUMNS} FROM moderation_actions WHERE id = ANY($1::uuid[])");
        let rows: Vec<ActionRow> = all(conn, sqlx::query_as(&sql).bind(ids.to_vec())).await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn latest_action(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        typ: &str,
    ) -> Result<Option<Action>, DbError> {
        let sql = format!(
            "SELECT {ACTION_COLUMNS} FROM moderation_actions \
             WHERE user_id = $1::uuid AND type = $2 ORDER BY created_at DESC LIMIT 1"
        );
        Ok(first(
            conn,
            sqlx::query_as::<_, ActionRow>(&sql).bind(user_id).bind(typ),
        )
        .await?
        .map(Into::into))
    }

    async fn count_ban_entries_of_actions(
        &self,
        conn: Conn<'_>,
        action_ids: &[String],
    ) -> Result<HashMap<String, i64>, DbError> {
        if action_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows: Vec<(String, i64)> = all(
            conn,
            sqlx::query_as(
                "SELECT action_id::text, count(*) FROM ban_entries \
                 WHERE action_id = ANY($1::uuid[]) GROUP BY action_id",
            )
            .bind(action_ids.to_vec()),
        )
        .await?;
        Ok(rows.into_iter().collect())
    }

    async fn create_appeal(&self, conn: Conn<'_>, a: &Appeal) -> Result<bool, DbError> {
        let n = exec(
            conn,
            sqlx::query(
                "INSERT INTO ban_appeals (id, user_id, action_id, sanction_type, message, \
                 locale, status, ip, created_at, updated_at) \
                 VALUES ($1::uuid, $2::uuid, $3::uuid, $4, $5, $6, $7, $8, $9, $10) \
                 ON CONFLICT DO NOTHING",
            )
            .bind(&a.id)
            .bind(&a.user_id)
            .bind(&a.action_id)
            .bind(&a.sanction_type)
            .bind(&a.message)
            .bind(&a.locale)
            .bind(&a.status)
            .bind(&a.ip)
            .bind(a.created_at)
            .bind(a.updated_at),
        )
        .await?;
        Ok(n > 0)
    }

    async fn appeal_by_id(&self, conn: Conn<'_>, id: &str) -> Result<Option<Appeal>, DbError> {
        let sql = format!("SELECT {APPEAL_COLUMNS} FROM ban_appeals WHERE id = $1::uuid");
        Ok(first(conn, sqlx::query_as::<_, AppealRow>(&sql).bind(id))
            .await?
            .map(Into::into))
    }

    async fn appeal_by_action(
        &self,
        conn: Conn<'_>,
        action_id: &str,
    ) -> Result<Option<Appeal>, DbError> {
        let sql = format!("SELECT {APPEAL_COLUMNS} FROM ban_appeals WHERE action_id = $1::uuid");
        Ok(
            first(conn, sqlx::query_as::<_, AppealRow>(&sql).bind(action_id))
                .await?
                .map(Into::into),
        )
    }

    async fn appeals_by_status(
        &self,
        conn: Conn<'_>,
        status: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<Appeal>, DbError> {
        let order = if status == "PENDING" {
            "ban_appeals.created_at ASC, ban_appeals.id ASC"
        } else {
            "ban_appeals.created_at DESC, ban_appeals.id DESC"
        };
        let sql = format!(
            "SELECT {APPEAL_COLUMNS} FROM ban_appeals WHERE status = $1 \
             ORDER BY {order} OFFSET $2 LIMIT $3"
        );
        let rows: Vec<AppealRow> = all(
            conn,
            sqlx::query_as(&sql).bind(status).bind(offset).bind(limit),
        )
        .await?;
        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn decide_appeal(
        &self,
        conn: Conn<'_>,
        id: &str,
        status: &str,
        note: &str,
        actor_id: &str,
        at: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        let n = exec(
            conn,
            sqlx::query(
                "UPDATE ban_appeals SET status = $2, note = $3, decided_by_id = $4::uuid, \
                 decided_at = $5, updated_at = $5 WHERE id = $1::uuid AND status = 'PENDING'",
            )
            .bind(id)
            .bind(status)
            .bind(note)
            .bind(actor_id)
            .bind(at),
        )
        .await?;
        Ok(n > 0)
    }
    async fn take_claim(
        &self,
        conn: Conn<'_>,
        item_type: &str,
        item_id: &str,
        moderator_id: &str,
        expires: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<bool, DbError> {
        // One statement, so two moderators racing for a free item cannot both win.
        let n = exec(
            conn,
            sqlx::query(
                "INSERT INTO moderation_claims (id, item_type, item_id, moderator_id, expires_at, \
                 created_at, updated_at) \
                 VALUES (gen_random_uuid(), $1, $2::uuid, $3::uuid, $4, $5, $5) \
                 ON CONFLICT (item_type, item_id) DO UPDATE \
                   SET moderator_id = EXCLUDED.moderator_id, expires_at = EXCLUDED.expires_at, \
                       updated_at = EXCLUDED.updated_at, \
                       created_at = CASE WHEN moderation_claims.moderator_id = EXCLUDED.moderator_id \
                         THEN moderation_claims.created_at ELSE EXCLUDED.created_at END \
                   WHERE moderation_claims.moderator_id = EXCLUDED.moderator_id \
                      OR moderation_claims.expires_at <= $5",
            )
            .bind(item_type)
            .bind(item_id)
            .bind(moderator_id)
            .bind(expires)
            .bind(now),
        )
        .await?;
        Ok(n > 0)
    }

    async fn release_claim(
        &self,
        conn: Conn<'_>,
        item_type: &str,
        item_id: &str,
        moderator_id: &str,
    ) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query(
                "DELETE FROM moderation_claims WHERE item_type = $1 AND item_id = $2::uuid \
                 AND moderator_id = $3::uuid",
            )
            .bind(item_type)
            .bind(item_id)
            .bind(moderator_id),
        )
        .await?;
        Ok(())
    }

    async fn drop_claims(
        &self,
        conn: Conn<'_>,
        item_type: &str,
        item_ids: &[String],
    ) -> Result<(), DbError> {
        if item_ids.is_empty() {
            return Ok(());
        }
        exec(
            conn,
            sqlx::query(
                "DELETE FROM moderation_claims WHERE item_type = $1 AND item_id = ANY($2::uuid[])",
            )
            .bind(item_type)
            .bind(item_ids),
        )
        .await?;
        Ok(())
    }

    async fn live_claims(
        &self,
        conn: Conn<'_>,
        item_type: &str,
        item_ids: &[String],
        now: DateTime<Utc>,
    ) -> Result<Vec<ClaimRow>, DbError> {
        if item_ids.is_empty() {
            return Ok(Vec::new());
        }
        let rows: Vec<ClaimDbRow> = all(
            conn,
            sqlx::query_as(
                "SELECT item_id::text, moderator_id::text, created_at, expires_at \
                 FROM moderation_claims \
                 WHERE item_type = $1 AND item_id = ANY($2::uuid[]) AND expires_at > $3",
            )
            .bind(item_type)
            .bind(item_ids)
            .bind(now),
        )
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| ClaimRow {
                item_id: r.item_id,
                moderator_id: r.moderator_id,
                created_at: r.created_at,
                expires_at: r.expires_at,
            })
            .collect())
    }

    async fn count_live_claims(
        &self,
        conn: Conn<'_>,
        moderator_id: &str,
        now: DateTime<Utc>,
    ) -> Result<i64, DbError> {
        count(
            conn,
            sqlx::query_as(
                "SELECT count(*) FROM moderation_claims \
                 WHERE moderator_id = $1::uuid AND expires_at > $2",
            )
            .bind(moderator_id)
            .bind(now),
        )
        .await
    }

    async fn sweep_claims(&self, conn: Conn<'_>, now: DateTime<Utc>) -> Result<(), DbError> {
        exec(
            conn,
            sqlx::query("DELETE FROM moderation_claims WHERE expires_at < $1").bind(now),
        )
        .await?;
        Ok(())
    }

    async fn pending_appeals(&self, conn: Conn<'_>) -> Result<i64, DbError> {
        count(
            conn,
            sqlx::query_as("SELECT count(*) FROM ban_appeals WHERE status = 'PENDING'"),
        )
        .await
    }
}
