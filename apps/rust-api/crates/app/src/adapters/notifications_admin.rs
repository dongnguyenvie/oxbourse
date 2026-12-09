//! `oxb_mod_notifications` consumes the staff accounts of the admin module (ENG-583): the address a
//! campaign test send goes to (MKT-13).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_admin::app::NotificationsReadsProvider;
use oxb_mod_notifications::Admins;

/// The admin reads as the notifications module's [`Admins`].
pub struct NotificationsAdmin {
    reads: Arc<NotificationsReadsProvider>,
}

impl NotificationsAdmin {
    /// The reads alone (`oxb_mod_admin::notifications_reads`): the admin module itself is built
    /// once, by `modules::admin`, and binds the staff validator there.
    pub fn new(deps: &Deps) -> Self {
        Self {
            reads: oxb_mod_admin::notifications_reads(deps, super::admin_users_consumers(deps)),
        }
    }
}

#[async_trait]
impl Admins for NotificationsAdmin {
    async fn admin_email(&self, admin_id: &str) -> Result<Option<String>, AppError> {
        self.reads.admin_email(admin_id).await
    }
}
