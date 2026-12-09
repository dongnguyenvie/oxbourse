use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::Asset;

/// What `listAssets` returns: the enabled assets with their networks.
#[derive(Debug, Clone, PartialEq)]
pub struct ListAssets {
    pub assets: Vec<Asset>,
}

impl UseCases {
    /// The enabled assets with their networks, by code (WAL-2, WAL-4).
    pub async fn list_assets(&self) -> Result<ListAssets, AppError> {
        let assets = self
            .registry()
            .await?
            .into_iter()
            .filter(|a| a.enabled)
            .collect();
        Ok(ListAssets { assets })
    }
}
