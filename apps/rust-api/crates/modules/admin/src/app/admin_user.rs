use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::AdminPrincipal;

use super::UseCases;
use super::get_user_detail::UserDetail;
use crate::domain::{Caller, admin_not_found};

impl UseCases {
    /// Loads every section of a member (ADM-9, ADM-10, `user:read`), or `NOT_FOUND` for an unknown
    /// member.
    pub async fn admin_user(
        &self,
        caller: &Caller,
        admin: &AdminPrincipal,
        id: &str,
    ) -> Result<UserDetail, AppError> {
        self.require(admin, caller, "adminUser", PermissionKey::UserRead)
            .await?;
        if !self.consumers.users.exists(id).await? {
            return Err(admin_not_found());
        }
        let private = Self::can_see_private(admin);
        let mut out = UserDetail {
            id: id.to_owned(),
            sections: Default::default(),
        };
        for sec in &self.consumers.sections {
            out.sections
                .insert(sec.name().to_owned(), sec.load(id, private).await?);
        }
        Ok(out)
    }
}
