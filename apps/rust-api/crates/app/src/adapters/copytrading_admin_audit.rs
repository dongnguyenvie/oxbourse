//! `oxb_mod_copytrading` records its staff actions in the admin audit log (CPY-50, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_admin::app::{AuditProvider, AuditRecorder};
use oxb_mod_copytrading::app::{Audit, StaffAction};

/// The admin `AuditProvider` as the copytrading module's [`Audit`].
pub struct CopytradingAudit {
    audit: Arc<dyn AuditProvider>,
}

impl CopytradingAudit {
    /// Wires the shared components.
    pub fn new(deps: &Deps) -> Self {
        Self {
            audit: Arc::new(AuditRecorder::new(deps.audit.clone(), deps.clock.clone())),
        }
    }
}

#[async_trait]
impl Audit for CopytradingAudit {
    async fn record(&self, tx: &mut Tx<'_>, action: StaffAction) -> Result<(), AppError> {
        self.audit.record(tx, action).await
    }
}
