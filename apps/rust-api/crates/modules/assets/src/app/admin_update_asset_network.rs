use oxb_kernel_core::AppError;
use serde_json::{Value, json};

use super::change::{Done, from_db, refused};
use super::{Meta, UseCases};
use crate::domain::{
    AUDIT_ACTION_NETWORK_UPDATE, AUDIT_ENTITY_NETWORK, Asset, Network, NetworkChanges,
};

/// What `adminUpdateAssetNetwork` returns: the asset with its networks.
#[derive(Debug, Clone, PartialEq)]
pub struct AdminUpdateAssetNetwork {
    pub asset: Asset,
}

/// What `adminUpdateAssetNetwork` takes.
pub type AdminUpdateAssetNetworkInput = NetworkChanges;

fn state(n: &Network) -> Value {
    json!({
        "minDeposit": n.min_deposit,
        "minWithdraw": n.min_withdraw,
        "maxWithdraw": n.max_withdraw,
        "withdrawFee": n.withdraw_fee,
        "confirmations": n.confirmations,
        "depositEnabled": n.deposit_enabled,
        "withdrawEnabled": n.withdraw_enabled,
    })
}

fn network<'a>(asset: &'a Asset, id: &str) -> Option<&'a Network> {
    asset.networks.iter().find(|n| n.id == id)
}

impl UseCases {
    /// Edits limits, fee and confirmations or turns deposits / withdrawals on or off (XAD-12,
    /// WAL-4); chain, kind, contract and decimals never change.
    pub async fn admin_update_asset_network(
        &self,
        actor_id: &str,
        asset_id: &str,
        network_id: &str,
        input: AdminUpdateAssetNetworkInput,
        meta: Meta,
    ) -> Result<AdminUpdateAssetNetwork, AppError> {
        let invalid = input.invalid();
        if !invalid.is_empty() {
            return Err(refused(invalid));
        }
        let before = self.fetch(asset_id).await?;
        let Some(prev) = network(&before, network_id) else {
            return Err(AppError::not_found("network not found"));
        };
        let prev = state(prev);
        let mut tx = self.db.begin().await.map_err(AppError::internal)?;
        match self
            .repo
            .update_network(tx.conn(), asset_id, network_id, &input)
            .await
        {
            Ok(true) => {}
            Ok(false) => {
                let _ = tx.rollback().await;
                return Err(AppError::not_found("network not found"));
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
                return Err(AppError::internal("asset vanished after update"));
            }
        };
        let next = network(&asset, network_id).map(state);
        self.finish(
            tx,
            actor_id,
            &meta,
            Done {
                action: AUDIT_ACTION_NETWORK_UPDATE,
                entity_type: AUDIT_ENTITY_NETWORK,
                entity_id: network_id,
                before: Some(prev),
                after: next,
            },
        )
        .await?;
        Ok(AdminUpdateAssetNetwork { asset })
    }
}
