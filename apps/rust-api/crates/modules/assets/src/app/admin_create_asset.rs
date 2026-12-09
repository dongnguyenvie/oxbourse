use oxb_kernel_core::{AppError, ids};
use serde_json::json;

use super::change::{Done, from_db, refused};
use super::{Meta, UseCases};
use crate::domain::{AUDIT_ACTION_ASSET_CREATE, AUDIT_ENTITY_ASSET, Asset, NewAsset};

/// What `adminCreateAsset` returns.
#[derive(Debug, Clone, PartialEq)]
pub struct AdminCreateAsset {
    pub asset: Asset,
}

/// What `adminCreateAsset` takes.
pub type AdminCreateAssetInput = NewAsset;

impl UseCases {
    /// Adds an asset, enabled and without networks, audited and announced by `assets.changed`
    /// (XAD-12, WAL-4). The scale never changes afterwards (WAL-3).
    pub async fn admin_create_asset(
        &self,
        actor_id: &str,
        input: AdminCreateAssetInput,
        meta: Meta,
    ) -> Result<AdminCreateAsset, AppError> {
        let invalid = input.invalid();
        if !invalid.is_empty() {
            return Err(refused(invalid));
        }
        let id = ids::new().to_string();
        let mut tx = self.db.begin().await.map_err(AppError::internal)?;
        if let Err(e) = self.repo.insert_asset(tx.conn(), &id, &input).await {
            let _ = tx.rollback().await;
            return Err(from_db(e));
        }
        let asset = match self.repo.find_asset(tx.conn(), &id).await {
            Ok(Some(a)) => a,
            Ok(None) => {
                let _ = tx.rollback().await;
                return Err(AppError::internal("asset vanished after insert"));
            }
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(AppError::internal(e));
            }
        };
        self.finish(
            tx,
            actor_id,
            &meta,
            Done {
                action: AUDIT_ACTION_ASSET_CREATE,
                entity_type: AUDIT_ENTITY_ASSET,
                entity_id: &id,
                before: None,
                after: Some(
                    json!({ "code": asset.code, "name": asset.name, "scale": asset.scale }),
                ),
            },
        )
        .await?;
        Ok(AdminCreateAsset { asset })
    }
}
