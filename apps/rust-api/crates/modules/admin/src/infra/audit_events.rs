//! The sqlx read of `admin_audit_events`.

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::ids;
use oxb_kernel_db::{Conn, DbError};
use serde_json::Value;

use super::store::PgStore;
use crate::app::{AuditFilter, AuditLogRepository, AuditRow};

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    actor_id: Option<String>,
    actor_email: Option<String>,
    action: String,
    entity_type: String,
    entity_id: Option<String>,
    target_user_id: Option<String>,
    before_state: Option<Value>,
    after_state: Option<Value>,
    request_id: Option<String>,
    created_at: DateTime<Utc>,
}

impl From<Row> for AuditRow {
    fn from(r: Row) -> Self {
        Self {
            id: r.id,
            actor_id: r.actor_id,
            actor_email: r.actor_email,
            action: r.action,
            entity_type: r.entity_type,
            entity_id: r.entity_id,
            target_user_id: r.target_user_id,
            before: r.before_state,
            after: r.after_state,
            request_id: r.request_id,
            created_at: r.created_at,
        }
    }
}

#[async_trait]
impl AuditLogRepository for PgStore {
    async fn query_audit(
        &self,
        conn: Conn<'_>,
        f: &AuditFilter,
        after_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<AuditRow>, DbError> {
        // A malformed id never matches.
        let bad = |s: &Option<String>| s.as_deref().is_some_and(|s| !ids::valid(s));
        if bad(&f.actor_id) || bad(&f.target_user_id) || after_id.is_some_and(|s| !ids::valid(s)) {
            return Ok(Vec::new());
        }
        // UUID v7: `id desc` is newest first and doubles as the keyset.
        let q = sqlx::query_as::<_, Row>(
            "SELECT e.id::text AS id, e.actor_id::text AS actor_id, a.email AS actor_email, \
             e.action, e.entity_type, e.entity_id, e.target_user_id::text AS target_user_id, \
             e.before_state, e.after_state, e.request_id, e.created_at \
             FROM admin_audit_events e LEFT JOIN admin_accounts a ON a.id = e.actor_id \
             WHERE ($1::uuid IS NULL OR e.actor_id = $1::uuid) \
             AND ($2::uuid IS NULL OR e.target_user_id = $2::uuid) \
             AND ($3::text IS NULL OR e.action = $3) \
             AND ($4::timestamptz IS NULL OR e.created_at >= $4) \
             AND ($5::timestamptz IS NULL OR e.created_at <= $5) \
             AND ($6::uuid IS NULL OR e.id < $6::uuid) \
             ORDER BY e.id DESC LIMIT $7",
        )
        .bind(f.actor_id.as_deref())
        .bind(f.target_user_id.as_deref())
        .bind(f.action.as_deref())
        .bind(f.from)
        .bind(f.to)
        .bind(after_id)
        .bind(limit);
        let mut g = conn.acquire().await?;
        let rows = q.fetch_all(&mut *g).await.map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(Into::into).collect())
    }
}
