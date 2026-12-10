//! `oxb_mod_apikeys` consumes the member status of the users module (ACC-72, XAP-7, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::Conn;
use oxb_kernel_platform::Deps;
use oxb_mod_apikeys::app::Members;
use oxb_mod_users::{AuthMembersProvider, UsersModule};
use uuid::Uuid;

/// The users `AuthMembersProvider` as the apikeys module's [`Members`].
pub struct ApikeysUsers {
    members: Arc<AuthMembersProvider>,
}

impl ApikeysUsers {
    /// Builds the provider on its own users module: the constructors only wire structs.
    pub fn new(deps: &Deps) -> Self {
        let users = UsersModule::new(deps, crate::modules::users_consumers(deps));
        Self {
            members: users.auth_members(),
        }
    }
}

#[async_trait]
impl Members for ApikeysUsers {
    async fn status(&self, conn: Conn<'_>, member_id: Uuid) -> Result<Option<String>, AppError> {
        Ok(self
            .members
            .find(conn, &member_id.to_string())
            .await?
            .map(|m| m.status))
    }
}
