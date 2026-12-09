//! `oxb_mod_wallet` reads the account age of the users module (WAL-26, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::Db;
use oxb_kernel_platform::Deps;
use oxb_mod_users::{AuthMembersProvider, UsersModule};
use oxb_mod_wallet::Members;

/// The users `AuthMembersProvider` as the wallet module's [`Members`].
pub struct WalletUsers {
    members: Arc<AuthMembersProvider>,
    db: Db,
}

impl WalletUsers {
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
impl Members for WalletUsers {
    async fn created_at(&self, user_id: &str) -> Result<Option<DateTime<Utc>>, AppError> {
        Ok(self
            .members
            .find(self.db.conn(), user_id)
            .await?
            .map(|m| m.created_at))
    }
}
