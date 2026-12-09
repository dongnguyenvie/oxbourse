//! The ledger's view of an asset (`AssetRef`: id, code, scale) read from the assets registry
//! through its reader, so no module but `assets` queries the `assets` table (ENG-567, ENG-583).
//! The binary and paper ledger adapters ask it for the asset their consumer trait names.

use std::sync::Arc;

use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_ledger::port::{AssetRef, Uuid};

/// The enabled assets of the registry as ledger [`AssetRef`]s (WAL-2).
pub struct LedgerAssets {
    reader: Arc<AssetsReader>,
}

impl LedgerAssets {
    /// The registry reader on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            reader: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
        }
    }

    /// The enabled asset with this code; `None` when it is unknown or disabled.
    ///
    /// # Errors
    /// The registry read fails, or its id is not a uuid.
    pub async fn enabled(&self, code: &str) -> Result<Option<AssetRef>, AppError> {
        let Some(a) = self.reader.by_code(code).await? else {
            return Ok(None);
        };
        if !a.enabled {
            return Ok(None);
        }
        Ok(Some(AssetRef {
            id: Uuid::parse_str(&a.id).map_err(AppError::internal)?,
            code: a.code,
            scale: a.scale,
        }))
    }
}
