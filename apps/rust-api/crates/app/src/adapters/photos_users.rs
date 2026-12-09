//! `oxb_mod_photos` consumes the members of the users module (ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_photos::app::Members;
use oxb_mod_users::{SafetyReadsProvider, UsersModule};

/// The users `SafetyReadsProvider` as the photos module's [`Members`].
pub struct PhotosUsers {
    reads: Arc<SafetyReadsProvider>,
}

impl PhotosUsers {
    pub fn new(deps: &Deps) -> Self {
        let users = UsersModule::new(deps, crate::modules::users_consumers(deps));
        Self {
            reads: users.safety_reads(),
        }
    }
}

#[async_trait]
impl Members for PhotosUsers {
    async fn visible(&self, user_id: &str) -> Result<bool, AppError> {
        Ok(!self.reads.shown(&[user_id.to_owned()]).await?.is_empty())
    }
}
