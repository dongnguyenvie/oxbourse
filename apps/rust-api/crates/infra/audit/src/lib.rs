//! `oxb_infra_audit`: the admin audit log (`admin_audit_events`).
//!
//! [`AuditWriter::write`] takes the caller's `&mut Tx`, so a change and its audit row commit
//! together and a failed write fails the transaction (RB-1 Design, `kernel/db`). Drivers:
//! [`PostgresAuditWriter`] (the `admin_audit_events` table) and [`MemoryAuditWriter`] (tests,
//! OpenAPI dump: records the event, touches no database).
//!
//! The actor IP and user agent are hashed (SHA-256 hex) and never stored raw; before/after states
//! are redacted by the caller.

#![deny(missing_docs)]
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;

use chrono::{DateTime, Utc};
use oxb_kernel_db::Tx;
use uuid::Uuid;

/// One audit row.
#[derive(Debug, Clone, Default)]
pub struct AuditEvent {
    /// Generated (UUID v7) when `None`.
    pub id: Option<Uuid>,
    /// The admin account; `None` for system events.
    pub actor_id: Option<Uuid>,
    /// Action.
    pub action: String,
    /// Entity type.
    pub entity_type: String,
    /// Entity id.
    pub entity_id: Option<String>,
    /// Target user id.
    pub target_user_id: Option<Uuid>,
    /// The request id of the call (the caller sets it).
    pub request_id: Option<String>,
    /// Before state.
    pub before_state: Option<serde_json::Value>,
    /// After state.
    pub after_state: Option<serde_json::Value>,
    /// Raw; hashed by the writer.
    pub actor_ip: Option<String>,
    /// Raw; hashed by the writer.
    pub user_agent: Option<String>,
    /// Now when `None`.
    pub created_at: Option<DateTime<Utc>>,
}

/// Why a write failed.
#[derive(Debug, thiserror::Error)]
pub enum AuditError {
    /// Db.
    #[error("audit: {0}")]
    Db(#[from] oxb_kernel_db::DbError),
}

/// A boxed future, so [`AuditWriter`] stays object safe (`Arc<dyn AuditWriter>` in Deps).
pub type AuditFuture<'a> = Pin<Box<dyn Future<Output = Result<(), AuditError>> + Send + 'a>>;

/// Appends events inside the caller's transaction.
pub trait AuditWriter: Send + Sync {
    /// Writes the audit event inside the caller's transaction.
    fn write<'a, 'c>(&'a self, tx: &'a mut Tx<'c>, event: AuditEvent) -> AuditFuture<'a>
    where
        'c: 'a;
}

fn hashed(s: Option<&str>) -> Option<String> {
    s.filter(|s| !s.is_empty())
        .map(|s| oxb_infra_security::sha256_hex(s.as_bytes()))
}

/// Writes to `admin_audit_events` on the transaction's connection.
#[derive(Debug, Clone, Copy, Default)]
pub struct PostgresAuditWriter;

impl AuditWriter for PostgresAuditWriter {
    fn write<'a, 'c>(&'a self, tx: &'a mut Tx<'c>, e: AuditEvent) -> AuditFuture<'a>
    where
        'c: 'a,
    {
        Box::pin(async move {
            let id = match e.id {
                Some(id) => id,
                None => oxb_kernel_core::ids::new(),
            };
            let created_at = e.created_at.unwrap_or_else(Utc::now);
            sqlx::query(
                "INSERT INTO admin_audit_events \
                 (id, actor_id, action, entity_type, entity_id, target_user_id, request_id, \
                  before_state, after_state, actor_ip_hash, user_agent_hash, created_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
            )
            .bind(id)
            .bind(e.actor_id)
            .bind(&e.action)
            .bind(&e.entity_type)
            .bind(e.entity_id.as_deref().filter(|s| !s.is_empty()))
            .bind(e.target_user_id)
            .bind(e.request_id.as_deref().filter(|s| !s.is_empty()))
            .bind(e.before_state.as_ref())
            .bind(e.after_state.as_ref())
            .bind(hashed(e.actor_ip.as_deref()))
            .bind(hashed(e.user_agent.as_deref()))
            .bind(created_at)
            .execute(tx.executor())
            .await
            .map_err(oxb_kernel_db::DbError::from_sqlx)?;
            Ok(())
        })
    }
}

/// Records events in memory; the transaction is ignored.
#[derive(Debug, Default)]
pub struct MemoryAuditWriter {
    events: Mutex<Vec<AuditEvent>>,
}

impl MemoryAuditWriter {
    /// Creates a new instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// The events written so far.
    pub fn events(&self) -> Vec<AuditEvent> {
        self.events.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

impl AuditWriter for MemoryAuditWriter {
    fn write<'a, 'c>(&'a self, _tx: &'a mut Tx<'c>, event: AuditEvent) -> AuditFuture<'a>
    where
        'c: 'a,
    {
        Box::pin(async move {
            if let Ok(mut g) = self.events.lock() {
                g.push(event);
            }
            Ok(())
        })
    }
}
