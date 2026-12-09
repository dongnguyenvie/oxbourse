//! `oxb_mod_subscriptions` consumes the accounts of the users module (ENG-583): a store notification
//! is bound to the member its account token names when that account exists (SUB-9).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_subscriptions::app::Accounts;
use oxb_mod_users::{SubscriptionsReadsProvider, UsersModule};

/// The users `SubscriptionsReadsProvider` as the subscriptions module's [`Accounts`].
pub struct SubscriptionsUsers {
    reads: Arc<SubscriptionsReadsProvider>,
}

impl SubscriptionsUsers {
    pub fn new(deps: &Deps) -> Self {
        let users = UsersModule::new(deps, crate::modules::users_consumers(deps));
        Self {
            reads: users.subscriptions_reads(),
        }
    }
}

#[async_trait]
impl Accounts for SubscriptionsUsers {
    async fn exists(&self, user_id: &str) -> Result<bool, AppError> {
        Ok(self.reads.account(user_id).await?.is_some())
    }
}
