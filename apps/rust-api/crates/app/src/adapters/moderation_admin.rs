//! `oxb_mod_moderation` consumes the staff accounts of the admin module (ENG-583): moderators carry
//! no name, the console shows their email.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_admin::app::ModerationReadsProvider;
use oxb_mod_moderation::Staff;

use super::admin_users_consumers;

/// The staff reads, from admin use cases built on the first call (admin comes first in the module
/// list but its handle is not shared across registrations); the staff validator is not bound again.
pub struct ModerationAdmin {
    deps: Deps,
    reads: OnceLock<Arc<ModerationReadsProvider>>,
}

impl ModerationAdmin {
    pub fn new(deps: &Deps) -> Self {
        Self {
            deps: deps.clone(),
            reads: OnceLock::new(),
        }
    }

    fn reads(&self) -> &Arc<ModerationReadsProvider> {
        self.reads.get_or_init(|| {
            oxb_mod_admin::moderation_reads(&self.deps, admin_users_consumers(&self.deps))
        })
    }
}

#[async_trait]
impl Staff for ModerationAdmin {
    async fn emails(&self, ids: &[String]) -> Result<HashMap<String, String>, AppError> {
        self.reads().staff_emails(ids).await
    }
}
