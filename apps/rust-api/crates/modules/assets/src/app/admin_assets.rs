use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::Asset;

/// What `adminAssets` returns: every asset, enabled or not, with its networks.
#[derive(Debug, Clone, PartialEq)]
pub struct AdminAssets {
    pub assets: Vec<Asset>,
}

impl UseCases {
    /// The whole registry for staff, read from the database so a change shows at once (XAD-12).
    pub async fn admin_assets(&self) -> Result<AdminAssets, AppError> {
        let assets = self
            .repo
            .list_assets(self.db.conn())
            .await
            .map_err(AppError::internal)?;
        Ok(AdminAssets { assets })
    }
}
