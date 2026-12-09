//! What other modules read and write of safety: block checks, flags, auto-hidden members,
//! moderation reads, the export. It needs only `Deps`, so the adapters of users and notifications
//! build it without a cycle with the consumers safety itself needs (ENG-583).

use std::collections::HashSet;
use std::sync::Arc;

use oxb_infra_events::{Publisher, PublisherExt};
use oxb_kernel_core::{AppError, Clock, ids};
use oxb_kernel_db::{Db, Tx};
use oxb_mod_safety_port::{FLAGGED, Flagged};
use serde_json::Value;

use super::ports::{Export, ModerationRepository, Repository};
use crate::domain::UserFlag;

/// The cross-module surface of the safety module.
#[derive(Clone)]
pub struct SafetyProvider {
    repo: Arc<dyn Repository>,
    moderation: Arc<dyn ModerationRepository>,
    db: Db,
    clock: Arc<dyn Clock>,
    events: Arc<dyn Publisher>,
}

impl SafetyProvider {
    pub fn new(
        repo: Arc<dyn Repository>,
        moderation: Arc<dyn ModerationRepository>,
        db: Db,
        clock: Arc<dyn Clock>,
        events: Arc<dyn Publisher>,
    ) -> Self {
        Self {
            repo,
            moderation,
            db,
            clock,
            events,
        }
    }

    /// The subset of `ids` in a block with the viewer, either way.
    pub async fn blocked_among(
        &self,
        viewer_id: &str,
        user_ids: &[String],
    ) -> Result<HashSet<String>, AppError> {
        if user_ids.is_empty() || !ids::valid(viewer_id) {
            return Ok(HashSet::new());
        }
        let valid: Vec<String> = user_ids.iter().filter(|i| ids::valid(i)).cloned().collect();
        if valid.is_empty() {
            return Ok(HashSet::new());
        }
        Ok(self
            .repo
            .blocked_among(self.db.conn(), viewer_id, &valid)
            .await?
            .into_iter()
            .collect())
    }

    /// A block between `a` and `b`, either way.
    pub async fn is_blocked(&self, a: &str, b: &str) -> Result<bool, AppError> {
        if !ids::valid(a) || !ids::valid(b) {
            return Ok(false);
        }
        Ok(self.repo.is_blocked(self.db.conn(), a, b).await?)
    }

    /// The members in a block with `user_id`, either way.
    pub async fn blocked_ids(&self, user_id: &str) -> Result<Vec<String>, AppError> {
        if !ids::valid(user_id) {
            return Ok(Vec::new());
        }
        Ok(self.repo.blocked_ids(self.db.conn(), user_id).await?)
    }

    /// The members with an open AUTO_HIDDEN flag (SAF-37, SAF-40).
    pub async fn auto_hidden_ids(&self) -> Result<Vec<String>, AppError> {
        Ok(self.repo.auto_hidden_ids(self.db.conn()).await?)
    }

    /// Closes the open flag of the type; false when none was open (SAF-22, SAF-28).
    pub async fn resolve_flag(
        &self,
        user_id: &str,
        typ: &str,
        resolution: &str,
    ) -> Result<bool, AppError> {
        Ok(self
            .repo
            .resolve_flag(self.db.conn(), user_id, typ, resolution, self.clock.now())
            .await?)
    }

    /// The safety part of the member's data export (ACC-141).
    pub async fn export(&self, user_id: &str) -> Result<Export, AppError> {
        Ok(self.repo.export(self.db.conn(), user_id).await?)
    }

    /// The reads and writes of moderation on reports and flags.
    pub fn moderation(&self) -> Arc<dyn ModerationRepository> {
        self.moderation.clone()
    }

    /// Opens a flag unless one of that type is open; an open one is raised to URGENT when asked
    /// (SAF-38). The flag and its `flagged` event commit with the caller's transaction. True when
    /// a new flag was made.
    pub async fn raise_flag_in(
        &self,
        tx: &mut Tx<'_>,
        user_id: &str,
        typ: &str,
        priority: &str,
        details: Option<Value>,
    ) -> Result<bool, AppError> {
        let now = self.clock.now();
        if let Some(open) = self.repo.open_flag(tx.conn(), user_id, typ).await? {
            if priority == "URGENT" && open.priority != priority {
                self.repo
                    .set_flag_priority(tx.conn(), &open.id, priority, now)
                    .await?;
            }
            return Ok(false);
        }
        let flag = UserFlag {
            id: ids::new_string(),
            user_id: user_id.to_owned(),
            r#type: typ.to_owned(),
            priority: priority.to_owned(),
            details,
            resolution: None,
            created_at: now,
            resolved_at: None,
            updated_at: now,
        };
        self.repo.create_flag(tx.conn(), &flag).await?;
        self.events
            .publish_json(
                tx,
                FLAGGED,
                &Flagged {
                    flag_id: flag.id,
                    user_id: user_id.to_owned(),
                    r#type: typ.to_owned(),
                },
            )
            .await
            .map_err(AppError::internal)?;
        Ok(true)
    }

    /// [`Self::raise_flag_in`] in its own transaction.
    pub async fn raise_flag(
        &self,
        user_id: &str,
        typ: &str,
        priority: &str,
        details: Option<Value>,
    ) -> Result<bool, AppError> {
        let mut tx = self.db.begin().await?;
        let made = self
            .raise_flag_in(&mut tx, user_id, typ, priority, details)
            .await?;
        tx.commit().await?;
        Ok(made)
    }

    /// Raises the flag and logs a failure: the caller's own outcome does not depend on it.
    pub async fn raise_flag_quietly(
        &self,
        user_id: &str,
        typ: &str,
        priority: &str,
        details: Option<Value>,
    ) {
        if let Err(e) = self.raise_flag(user_id, typ, priority, details).await {
            tracing::error!(user_id, typ, error = %e, "safety: raising a flag failed");
        }
    }

    pub(super) fn repo(&self) -> &Arc<dyn Repository> {
        &self.repo
    }
}
