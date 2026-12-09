use oxb_kernel_core::AppError;
use serde_json::json;

use super::change::{Done, refused};
use super::{Meta, UseCases};
use crate::domain::{AUDIT_ACTION_ASSET_UPDATE, AUDIT_ENTITY_ASSET, Asset, AssetChanges};

/// What `adminUpdateAsset` returns.
#[derive(Debug, Clone, PartialEq)]
pub struct AdminUpdateAsset {
    pub asset: Asset,
}

/// What `adminUpdateAsset` takes.
pub type AdminUpdateAssetInput = AssetChanges;

impl UseCases {
    /// Renames or enables / disables an asset (XAD-12), audited with its before and after.
    pub async fn admin_update_asset(
        &self,
        actor_id: &str,
        asset_id: &str,
        input: AdminUpdateAssetInput,
        meta: Meta,
    ) -> Result<AdminUpdateAsset, AppError> {
        let invalid = input.invalid();
        if !invalid.is_empty() {
            return Err(refused(invalid));
        }
        let before = self.fetch(asset_id).await?;
        let mut tx = self.db.begin().await.map_err(AppError::internal)?;
        match self.repo.update_asset(tx.conn(), asset_id, &input).await {
            Ok(true) => {}
            Ok(false) => {
                let _ = tx.rollback().await;
                return Err(AppError::not_found("asset not found"));
            }
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(AppError::internal(e));
            }
        }
        let after = match self.repo.find_asset(tx.conn(), asset_id).await {
            Ok(Some(a)) => a,
            Ok(None) | Err(_) => {
                let _ = tx.rollback().await;
                return Err(AppError::internal("asset vanished after update"));
            }
        };
        self.finish(
            tx,
            actor_id,
            &meta,
            Done {
                action: AUDIT_ACTION_ASSET_UPDATE,
                entity_type: AUDIT_ENTITY_ASSET,
                entity_id: asset_id,
                before: Some(json!({ "name": before.name, "enabled": before.enabled })),
                after: Some(json!({ "name": after.name, "enabled": after.enabled })),
            },
        )
        .await?;
        Ok(AdminUpdateAsset { asset: after })
    }
}
