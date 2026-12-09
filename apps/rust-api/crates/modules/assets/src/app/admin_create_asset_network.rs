use oxb_kernel_core::{AppError, ids};
use serde_json::json;

use super::change::{Done, from_db, refused};
use super::{Meta, UseCases};
use crate::domain::{AUDIT_ACTION_NETWORK_CREATE, AUDIT_ENTITY_NETWORK, Asset, NewNetwork};

/// What `adminCreateAssetNetwork` returns: the asset with its networks.
#[derive(Debug, Clone, PartialEq)]
pub struct AdminCreateAssetNetwork {
    pub asset: Asset,
}

/// What `adminCreateAssetNetwork` takes.
pub type AdminCreateAssetNetworkInput = NewNetwork;

impl UseCases {
    /// Adds a network to an asset with deposits and withdrawals off (XAD-12, WAL-4); staff turn
    /// them on once the watcher is ready.
    pub async fn admin_create_asset_network(
        &self,
        actor_id: &str,
        asset_id: &str,
        input: AdminCreateAssetNetworkInput,
        meta: Meta,
    ) -> Result<AdminCreateAssetNetwork, AppError> {
        let invalid = input.invalid();
        if !invalid.is_empty() {
            return Err(refused(invalid));
        }
        let id = ids::new().to_string();
        let mut tx = self.db.begin().await.map_err(AppError::internal)?;
        match self
            .repo
            .insert_network(tx.conn(), &id, asset_id, &input)
            .await
        {
            Ok(true) => {}
            Ok(false) => {
                let _ = tx.rollback().await;
                return Err(AppError::not_found("asset not found"));
            }
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(from_db(e));
            }
        }
        let asset = match self.repo.find_asset(tx.conn(), asset_id).await {
            Ok(Some(a)) => a,
            Ok(None) | Err(_) => {
                let _ = tx.rollback().await;
                return Err(AppError::internal("asset vanished after insert"));
            }
        };
        self.finish(
            tx,
            actor_id,
            &meta,
            Done {
                action: AUDIT_ACTION_NETWORK_CREATE,
                entity_type: AUDIT_ENTITY_NETWORK,
                entity_id: &id,
                before: None,
                after: Some(json!({
                    "assetId": asset_id,
                    "chainId": input.chain_id,
                    "kind": input.kind,
                    "contractAddress": input.contract_address,
                    "decimals": input.decimals,
                    "minDeposit": input.min_deposit,
                    "minWithdraw": input.min_withdraw,
                    "maxWithdraw": input.max_withdraw,
                    "withdrawFee": input.withdraw_fee,
                    "confirmations": input.confirmations,
                })),
            },
        )
        .await?;
        Ok(AdminCreateAssetNetwork { asset })
    }
}
