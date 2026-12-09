use crate::domain::errors;
use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::Asset;

/// What `getAsset` returns.
#[derive(Debug, Clone, PartialEq)]
pub struct GetAsset {
    pub asset: Asset,
}

impl UseCases {
    /// One enabled asset by code (WAL-2); a disabled or unknown code is NOT_FOUND.
    pub async fn get_asset(&self, code: &str) -> Result<GetAsset, AppError> {
        self.registry()
            .await?
            .into_iter()
            .find(|a| a.enabled && a.matches(code))
            .map(|asset| GetAsset { asset })
            .ok_or_else(errors::asset_not_found)
    }
}
