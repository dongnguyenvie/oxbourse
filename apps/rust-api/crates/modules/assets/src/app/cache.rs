//! The registry snapshot on the byte [`Cache`] (WAL-4). The cache is an optimisation: every failure
//! is a miss, never an error. `assets.changed` deletes the key; the TTL bounds a missed event.

use std::time::Duration;

use oxb_infra_cache::Cache;
use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::Asset;

pub(super) const REGISTRY_KEY: &str = "assets:registry:all";
pub(super) const REGISTRY_TTL: Duration = Duration::from_secs(5 * 60);

impl UseCases {
    /// The whole registry, from the cache or the repository.
    pub(super) async fn registry(&self) -> Result<Vec<Asset>, AppError> {
        if let Some(hit) = read(self.cache.as_ref()).await {
            return Ok(hit);
        }
        let assets = self
            .repo
            .list_assets(self.db.conn())
            .await
            .map_err(AppError::internal)?;
        if let Ok(bytes) = serde_json::to_vec(&assets)
            && let Err(e) = self.cache.set(REGISTRY_KEY, &bytes, REGISTRY_TTL).await
        {
            tracing::warn!(error = %e, "assets: registry cache write failed (ENG-80)");
        }
        Ok(assets)
    }

    /// Drops the snapshot; the next read reloads it.
    pub(super) async fn invalidate_registry(&self) {
        if let Err(e) = self.cache.delete(&[REGISTRY_KEY]).await {
            tracing::warn!(error = %e, "assets: registry cache invalidation failed (ENG-80)");
        }
    }
}

async fn read(cache: &dyn Cache) -> Option<Vec<Asset>> {
    let bytes = cache.get(REGISTRY_KEY).await.ok()??;
    serde_json::from_slice(&bytes).ok()
}
