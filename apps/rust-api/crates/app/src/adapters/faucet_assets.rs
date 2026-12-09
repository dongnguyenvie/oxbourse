//! `oxb_mod_faucet` reads registry assets (WAL-2) through the assets module's reader, never its
//! tables (ENG-567, ENG-583): this adapter maps the port's `AssetInfo` to the faucet's `Asset`.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_faucet::app::Assets;
use oxb_mod_faucet::domain::Asset;
use uuid::Uuid;

/// The assets registry as the faucet module's [`Assets`].
pub struct FaucetAssets {
    reader: Arc<AssetsReader>,
}

impl FaucetAssets {
    /// The registry reader on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            reader: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
        }
    }
}

#[async_trait]
impl Assets for FaucetAssets {
    async fn assets(&self, codes: &[String]) -> Result<Vec<Asset>, AppError> {
        self.reader
            .list()
            .await?
            .into_iter()
            .filter(|a| codes.contains(&a.code))
            .map(|a| {
                Ok(Asset {
                    id: Uuid::parse_str(&a.id).map_err(AppError::internal)?,
                    code: a.code,
                    enabled: a.enabled,
                })
            })
            .collect()
    }
}
