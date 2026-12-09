//! `oxb_mod_users` consumes the files each module adds to the data export (ACC-141, ENG-583): one
//! slot per module, empty until the module is ported.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_chats::ChatsProvider;
use oxb_mod_safety::SafetyProvider;
use oxb_mod_subscriptions::SubscriptionsProvider;
use oxb_mod_users::{ExportRecord, Exports, PhotosExport, SafetyExport};
use serde_json::{Value, json};

use super::UsersPhotos;

/// The photos, chats, safety and subscriptions parts through their providers.
pub struct UsersExports {
    photos: UsersPhotos,
    chats: Arc<ChatsProvider>,
    safety: SafetyProvider,
    subscriptions: SubscriptionsProvider,
}

impl UsersExports {
    pub fn new(deps: &Deps) -> Self {
        Self {
            photos: UsersPhotos::new(deps),
            chats: oxb_mod_chats::provider(deps),
            safety: oxb_mod_safety::provider(deps),
            subscriptions: oxb_mod_subscriptions::provider(deps),
        }
    }
}

#[async_trait]
impl Exports for UsersExports {
    async fn photos(&self, user_id: &str) -> Result<PhotosExport, AppError> {
        self.photos.export(user_id).await
    }

    async fn messages(&self, user_id: &str) -> Result<Vec<ExportRecord>, AppError> {
        Ok(self
            .chats
            .export(user_id)
            .await?
            .into_iter()
            .map(|m| ExportRecord {
                row: m.row(),
                key: m.id,
                ref_id: m.recipient_id,
            })
            .collect())
    }

    async fn safety(&self, user_id: &str) -> Result<SafetyExport, AppError> {
        let data = self.safety.export(user_id).await?;
        let blocks = data
            .blocks
            .into_iter()
            .map(|b| ExportRecord {
                row: json!({ "at": b.at }),
                key: b.blocked_id.clone(),
                ref_id: b.blocked_id,
            })
            .collect();
        let reports = data
            .reports
            .into_iter()
            .map(|r| ExportRecord {
                row: json!({
                    "reasons": r.reasons,
                    "details": r.details,
                    "context": r.context,
                    "status": r.status,
                    "at": r.at,
                }),
                key: r.reported_id.clone(),
                ref_id: r.reported_id,
            })
            .collect();
        Ok(SafetyExport { blocks, reports })
    }

    /// The store purchases and entitlements.
    async fn subscriptions(&self, user_id: &str) -> Result<Value, AppError> {
        let e = self.subscriptions.export(user_id).await?;
        serde_json::to_value(e).map_err(AppError::internal)
    }

    // No notifications slot: the export has no notifications file (ACC-141); push tokens and
    // toggles are device settings, dropped on purge (RB-5.3).
}
