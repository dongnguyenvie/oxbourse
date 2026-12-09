//! `oxb_mod_support` asks which staff role grants a permission (ENG-583).

use oxb_kernel_core::enums::PermissionKey;
use oxb_mod_support::app::Staff;

/// Answers from the admin module's role table (`oxb_mod_admin_port`), the
/// Rust port of `packages/core` `ROLE_PERMISSIONS`.
pub struct SupportAdmin;

impl Staff for SupportAdmin {
    fn grants(&self, role: &str, permission: PermissionKey) -> bool {
        oxb_mod_admin::role_grants(role, permission)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moderator_gets_moderation_but_not_admin_only_grants() {
        assert!(SupportAdmin.grants("moderator", PermissionKey::UserRead));
        assert!(!SupportAdmin.grants("moderator", PermissionKey::AuditRead));
    }

    #[test]
    fn admin_is_a_superset_of_moderator() {
        assert!(SupportAdmin.grants("admin", PermissionKey::UserRead));
        assert!(SupportAdmin.grants("admin", PermissionKey::AuditRead));
    }

    #[test]
    fn unknown_role_grants_nothing() {
        assert!(!SupportAdmin.grants("nobody", PermissionKey::UserRead));
        assert!(!SupportAdmin.grants("", PermissionKey::AuditRead));
    }
}
