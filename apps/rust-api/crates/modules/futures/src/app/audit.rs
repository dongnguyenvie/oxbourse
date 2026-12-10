//! The staff permission check of the admin operations (all reads, so no audit rows of their own).

use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminPrincipal, GuardState, StaffCall};

use super::UseCases;

/// The admin and the client of a staff request, for the audit log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    pub ip: String,
    pub user_agent: String,
    pub request_id: String,
}

impl UseCases {
    /// Refuses with 403 `PERMISSION_REQUIRED`, audited, unless the role of `admin` grants `perm`
    /// (the one staff check, ADM-6, ENG-71).
    pub async fn require(
        &self,
        admin: &AdminPrincipal,
        meta: &Meta,
        operation: &str,
        perm: PermissionKey,
    ) -> Result<(), AppError> {
        self.guards()
            .require_permission(StaffCall {
                admin,
                operation,
                permission: perm,
                ip: &meta.ip,
                user_agent: &meta.user_agent,
                request_id: &meta.request_id,
            })
            .await
    }
}
