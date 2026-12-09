//! What other modules consume through `oxb_mod_assets_port`: the registry as DTOs, disabled
//! assets included (a consumer decides what a disabled one means, WAL-5).

use std::sync::Arc;

use oxb_kernel_core::AppError;
use oxb_mod_assets_port::{AssetInfo, NetworkInfo};

use super::UseCases;
use crate::domain::Asset;

pub struct AssetsReader {
    cases: Arc<UseCases>,
}

impl AssetsReader {
    pub fn new(cases: Arc<UseCases>) -> Self {
        Self { cases }
    }

    /// Every asset with its networks, by code.
    pub async fn list(&self) -> Result<Vec<AssetInfo>, AppError> {
        Ok(self.cases.registry().await?.into_iter().map(info).collect())
    }

    /// One asset by code, enabled or not.
    pub async fn by_code(&self, code: &str) -> Result<Option<AssetInfo>, AppError> {
        Ok(self
            .cases
            .registry()
            .await?
            .into_iter()
            .find(|a| a.matches(code))
            .map(info))
    }
}

fn info(a: Asset) -> AssetInfo {
    AssetInfo {
        id: a.id,
        code: a.code,
        name: a.name,
        scale: a.scale,
        enabled: a.enabled,
        withdraw_daily_limit: a.withdraw_daily_limit,
        withdraw_review_threshold: a.withdraw_review_threshold,
        withdraw_dual_threshold: a.withdraw_dual_threshold,
        networks: a
            .networks
            .into_iter()
            .map(|n| NetworkInfo {
                id: n.id,
                chain_id: n.chain_id,
                kind: n.kind,
                contract_address: n.contract_address,
                decimals: n.decimals,
                min_deposit: n.min_deposit,
                min_withdraw: n.min_withdraw,
                max_withdraw: n.max_withdraw,
                withdraw_fee: n.withdraw_fee,
                confirmations: n.confirmations,
                deposit_enabled: n.deposit_enabled,
                withdraw_enabled: n.withdraw_enabled,
                sweep_min: n.sweep_min,
                hot_wallet_max: n.hot_wallet_max,
            })
            .collect(),
    }
}
