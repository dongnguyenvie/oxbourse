//! `oxb_mod_faucet` asks the users module whether a member exists (FCT-20, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Db;
use oxb_kernel_platform::Deps;
use oxb_mod_faucet::Members;
use oxb_mod_faucet::ledger_port::Uuid;
use oxb_mod_users::{AuthMembersProvider, UsersModule};

/// The users `AuthMembersProvider` as the faucet module's [`Members`].
pub struct FaucetUsers {
    members: Arc<AuthMembersProvider>,
    db: Db,
}

impl FaucetUsers {
    /// Builds the provider on its own users module: the constructors only wire structs.
    pub fn new(deps: &Deps) -> Self {
        let users = UsersModule::new(deps, crate::modules::users_consumers(deps));
        Self {
            members: users.auth_members(),
            db: deps.db.clone(),
        }
    }
}

#[async_trait]
impl Members for FaucetUsers {
    async fn exists(&self, user_id: Uuid) -> Result<bool, AppError> {
        Ok(self
            .members
            .find(self.db.conn(), &user_id.to_string())
            .await?
            .is_some())
    }
}
