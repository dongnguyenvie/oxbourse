//! `oxb_mod_wallet` reads the asset registry (WAL-2) through the assets module's reader, never its
//! tables (ENG-567, ENG-583): this adapter maps the port's `AssetInfo` to the wallet's words.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_assets_port::{AssetInfo, NetworkInfo};
use oxb_mod_wallet::app::AssetRegistry;
use oxb_mod_wallet::domain::{RegistryAsset, RegistryNetwork};
use uuid::Uuid;

/// The assets registry as the wallet module's [`AssetRegistry`].
pub struct WalletAssets {
    reader: Arc<AssetsReader>,
}

impl WalletAssets {
    /// The registry reader on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            reader: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
        }
    }
}

fn id(text: &str) -> Result<Uuid, AppError> {
    Uuid::parse_str(text).map_err(AppError::internal)
}

fn network(n: NetworkInfo) -> Result<RegistryNetwork, AppError> {
    Ok(RegistryNetwork {
        id: id(&n.id)?,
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
}

fn asset(a: AssetInfo) -> Result<RegistryAsset, AppError> {
    Ok(RegistryAsset {
        id: id(&a.id)?,
        code: a.code,
        scale: a.scale,
        enabled: a.enabled,
        withdraw_daily_limit: a.withdraw_daily_limit,
        withdraw_review_threshold: a.withdraw_review_threshold,
        withdraw_dual_threshold: a.withdraw_dual_threshold,
        networks: a
            .networks
            .into_iter()
            .map(network)
            .collect::<Result<_, _>>()?,
    })
}

#[async_trait]
impl AssetRegistry for WalletAssets {
    async fn assets(&self) -> Result<Vec<RegistryAsset>, AppError> {
        self.reader.list().await?.into_iter().map(asset).collect()
    }
}
