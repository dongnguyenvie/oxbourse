//! The use cases of the assets module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared in [`ports`], so a use case
//! never sees sqlx.

mod admin_assets;
mod admin_create_asset;
mod admin_create_asset_network;
mod admin_update_asset;
mod admin_update_asset_network;
mod audit;
mod cache;
mod change;
mod get_asset;
mod list_assets;
mod on_changed;
pub mod ports;
mod publish_changed;
mod reader;

pub use admin_assets::AdminAssets;
pub use admin_create_asset::{AdminCreateAsset, AdminCreateAssetInput};
pub use admin_create_asset_network::{AdminCreateAssetNetwork, AdminCreateAssetNetworkInput};
pub use admin_update_asset::{AdminUpdateAsset, AdminUpdateAssetInput};
pub use admin_update_asset_network::{AdminUpdateAssetNetwork, AdminUpdateAssetNetworkInput};
pub use audit::Meta;
pub use get_asset::GetAsset;
pub use list_assets::ListAssets;
pub use oxb_mod_admin_port::StaffAction;
pub use ports::{Audit, Repository};
pub use reader::AssetsReader;

use std::sync::Arc;

use oxb_infra_cache::Cache;
use oxb_infra_events::Publisher;
use oxb_kernel_core::Clock;
use oxb_kernel_db::Db;
use oxb_kernel_http::{GuardState, Guards};

/// The use cases of the module on their shared components.
pub struct UseCases {
    repo: Arc<dyn Repository>,
    db: Db,
    cache: Arc<dyn Cache>,
    #[allow(dead_code)]
    clock: Arc<dyn Clock>,
    events: Arc<dyn Publisher>,
    audit: Arc<dyn Audit>,
    guards: Arc<Guards>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(
        repo: Arc<dyn Repository>,
        db: Db,
        cache: Arc<dyn Cache>,
        clock: Arc<dyn Clock>,
        events: Arc<dyn Publisher>,
        audit: Arc<dyn Audit>,
        guards: Arc<Guards>,
    ) -> Self {
        Self {
            repo,
            db,
            cache,
            clock,
            events,
            audit,
            guards,
        }
    }
}

/// Gives the `AdminAuth` extractor the guards of `Deps`.
impl GuardState for UseCases {
    fn guards(&self) -> &Guards {
        &self.guards
    }
}
