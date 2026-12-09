//! The automatic flags in the console: safety raises and owns them, moderation reads the queue and
//! resolves them.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::MemberStatus;

use super::UseCases;
use crate::domain::{FlagRow, Transition};

/// A flag in the queue (MOD-39).
#[derive(Debug, Clone, PartialEq)]
pub struct FlagItem {
    pub id: String,
    pub user_id: String,
    pub user_name: Option<String>,
    pub user_status: Option<String>,
    pub r#type: String,
    pub priority: String,
    pub details: Option<serde_json::Value>,
    pub resolution: Option<String>,
    pub created_at: DateTime<Utc>,
    pub resolved_at: Option<DateTime<Utc>>,
}

impl UseCases {
    /// Renders flags with their member's name and status (one batch).
    pub(super) async fn flag_items(&self, rows: &[FlagRow]) -> Result<Vec<FlagItem>, AppError> {
        let ids: Vec<String> = rows.iter().map(|f| f.user_id.clone()).collect();
        let states = if ids.is_empty() {
            Default::default()
        } else {
            self.consumers.accounts.states(&ids).await?
        };
        Ok(rows
            .iter()
            .map(|f| {
                let state = states.get(&f.user_id);
                FlagItem {
                    id: f.id.clone(),
                    user_id: f.user_id.clone(),
                    user_name: state.and_then(|s| s.name.clone()),
                    user_status: state.map(|s| s.status.clone()),
                    r#type: f.r#type.clone(),
                    priority: f.priority.clone(),
                    details: f.details.clone().filter(|d| !d.is_null()),
                    resolution: f.resolution.clone(),
                    created_at: f.created_at,
                    resolved_at: f.resolved_at,
                }
            })
            .collect())
    }

    /// Ends an auto-hide: the flag resolves and HIDDEN returns to ACTIVE (SAF-22, SAF-37); a failure
    /// is logged.
    pub(super) async fn lift_auto_hide(&self, user_id: &str, resolution: &str) {
        if let Err(e) = self
            .consumers
            .flags
            .resolve_flag(user_id, "AUTO_HIDDEN", resolution)
            .await
        {
            tracing::error!(user_id, error = %e, "moderation: lifting an auto-hide failed");
            return;
        }
        let state = match self.consumers.accounts.state(self.db.conn(), user_id).await {
            Ok(Some(s)) if s.status == MemberStatus::Hidden.as_str() => s,
            _ => return,
        };
        let to = Transition {
            status: MemberStatus::Active.as_str().to_owned(),
            suspended_until: state.suspended_until,
        };
        let res = async {
            let mut tx = self.db.begin().await?;
            if let Err(e) = self
                .consumers
                .accounts
                .set_status(&mut tx, user_id, &to)
                .await
            {
                let _ = tx.rollback().await;
                return Err(e);
            }
            tx.commit().await?;
            Ok::<(), AppError>(())
        }
        .await;
        if let Err(e) = res {
            tracing::error!(user_id, error = %e, "moderation: reactivating a member failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::Harness;

    #[tokio::test]
    async fn lift_auto_hide_rules() {
        let Some(h) = Harness::with_db() else { return };
        // A hidden member is reactivated and the flag resolves.
        let hidden = h.member("HIDDEN");
        h.flag(&hidden, "AUTO_HIDDEN", "NORMAL", 5);
        h.cases.lift_auto_hide(&hidden, "DISMISS").await;
        assert_eq!(h.status_of(&hidden), "ACTIVE");
        assert!(
            h.flags
                .rows
                .lock()
                .unwrap()
                .iter()
                .all(|f| f.resolution.as_deref() == Some("DISMISS"))
        );
        // Another status stays: the flag resolves, nothing else changes.
        for status in ["SUSPENDED", "BANNED", "ACTIVE"] {
            let u = h.member(status);
            h.flag(&u, "AUTO_HIDDEN", "NORMAL", 5);
            h.cases.lift_auto_hide(&u, "DISMISS").await;
            assert_eq!(h.status_of(&u), status);
        }
        assert!(
            h.flags
                .rows
                .lock()
                .unwrap()
                .iter()
                .all(|f| f.resolved_at.is_some())
        );
        assert_eq!(h.flags.resolved.lock().unwrap().len(), 4);
    }
}
