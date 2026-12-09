//! `oxb_mod_assets` records its staff actions through the admin module's audit provider
//! (ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_admin::app::{AuditProvider, AuditRecorder};
use oxb_mod_assets::app::{Audit, StaffAction};

/// The admin `AuditProvider` as assets' [`Audit`].
pub struct AssetsAdmin {
    audit: Arc<dyn AuditProvider>,
}

impl AssetsAdmin {
    pub fn new(deps: &Deps) -> Self {
        Self {
            audit: Arc::new(AuditRecorder::new(deps.audit.clone(), deps.clock.clone())),
        }
    }
}

#[async_trait]
impl Audit for AssetsAdmin {
    async fn record(&self, tx: &mut Tx<'_>, action: StaffAction) -> Result<(), AppError> {
        self.audit.record(tx, action).await
    }
}
