//! The use cases of the assets module, one per file. [`UseCases`] holds what they share and each use
//! case is one method in its own file; the traits they need are declared in [`ports`], so a use case
//! never sees sqlx.

mod cache;
mod get_asset;
mod list_assets;
mod on_changed;
pub mod ports;
mod publish_changed;
mod reader;

pub use get_asset::GetAsset;
pub use list_assets::ListAssets;
pub use ports::Repository;
pub use reader::AssetsReader;

use std::sync::Arc;

use oxb_infra_cache::Cache;
use oxb_infra_events::Publisher;
use oxb_kernel_core::Clock;
use oxb_kernel_db::Db;

/// The use cases of the module on their shared components.
// `clock` and `events` are read by the staff writes (OXB-3.9) and `publish_changed`.
#[allow(dead_code)]
pub struct UseCases {
    repo: Arc<dyn Repository>,
    db: Db,
    cache: Arc<dyn Cache>,
    clock: Arc<dyn Clock>,
    events: Arc<dyn Publisher>,
}

impl UseCases {
    /// Binds the use cases to their components.
    pub fn new(
        repo: Arc<dyn Repository>,
        db: Db,
        cache: Arc<dyn Cache>,
        clock: Arc<dyn Clock>,
        events: Arc<dyn Publisher>,
    ) -> Self {
        Self {
            repo,
            db,
            cache,
            clock,
            events,
        }
    }
}
