//! `oxb_mod_spot` reads the asset registry and records its staff actions through the assets and
//! admin modules (ENG-583).

use std::sync::Arc;

use async_trait::async_trait;

use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_admin::app::{AuditProvider, AuditRecorder};
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_spot::app::{AssetRef, Assets, Audit, StaffAction};
use uuid::Uuid;

/// The admin `AuditProvider` as spot's [`Audit`].
pub struct SpotAudit {
    audit: Arc<dyn AuditProvider>,
}

impl SpotAudit {
    pub fn new(deps: &Deps) -> Self {
        Self {
            audit: Arc::new(AuditRecorder::new(deps.audit.clone(), deps.clock.clone())),
        }
    }
}

#[async_trait]
impl Audit for SpotAudit {
    async fn record(&self, tx: &mut Tx<'_>, action: StaffAction) -> Result<(), AppError> {
        self.audit.record(tx, action).await
    }
}

/// The asset registry reader as spot's [`Assets`].
pub struct SpotAssets {
    reader: Arc<AssetsReader>,
}

impl SpotAssets {
    /// A reader over the shared components; it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            reader: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
        }
    }
}

#[async_trait]
impl Assets for SpotAssets {
    async fn asset(&self, id: Uuid) -> Result<Option<AssetRef>, AppError> {
        let id = id.to_string();
        Ok(self
            .reader
            .list()
            .await?
            .into_iter()
            .find(|a| a.id == id)
            .and_then(|a| {
                Some(AssetRef {
                    id: a.id.parse().ok()?,
                    code: a.code,
                    scale: a.scale,
                    enabled: a.enabled,
                })
            }))
    }
}
