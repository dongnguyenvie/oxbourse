use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::{AppError, Page};
use oxb_kernel_http::AdminPrincipal;

use super::UseCases;
use super::search_users::{UserListItem, UserSearch};
use crate::domain::Caller;

impl UseCases {
    /// The member search of the console (ADM-8, `user:read`); the data belongs to the users module.
    /// The email is masked without `user:read_private`.
    pub async fn admin_users(
        &self,
        caller: &Caller,
        admin: &AdminPrincipal,
        mut q: UserSearch,
    ) -> Result<Page<UserListItem>, AppError> {
        self.require(admin, caller, "adminUsers", PermissionKey::UserRead)
            .await?;
        q.can_see_private = Self::can_see_private(admin);
        // ADM-6: an address search needs `user:read_private`; the refusal is audited.
        if q.query.contains('@') && !q.can_see_private {
            self.require(
                admin,
                caller,
                "adminUsers.searchByEmail",
                PermissionKey::UserReadPrivate,
            )
            .await?;
        }
        self.consumers.users.search(q).await
    }
}
