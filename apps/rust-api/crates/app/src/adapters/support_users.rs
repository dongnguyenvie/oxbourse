//! `oxb_mod_support` consumes the account reads of the users module (ENG-583).

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_support::SupportMember;
use oxb_mod_support::app::Members;
use oxb_mod_users::{SupportReadsProvider, UsersModule};

/// The users [`SupportReadsProvider`] as the support module's [`Members`].
pub struct SupportUsers {
    reads: Arc<SupportReadsProvider>,
}

impl SupportUsers {
    /// Builds the provider on its own users module: the constructors only wire structs.
    pub fn new(deps: &Deps) -> Self {
        let users = UsersModule::new(deps, crate::modules::users_consumers(deps));
        Self {
            reads: users.support_reads(),
        }
    }
}

#[async_trait]
impl Members for SupportUsers {
    async fn members(&self, ids: &[String]) -> Result<HashMap<String, SupportMember>, AppError> {
        self.reads.members(ids).await
    }
}
