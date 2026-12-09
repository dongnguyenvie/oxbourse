//! `oxb_mod_faucet` asks which staff role grants a permission (FCT-23, ENG-583).

use oxb_kernel_core::enums::PermissionKey;
use oxb_mod_faucet::Staff;

/// Answers from the admin module's role table (`ROLE_PERMISSIONS`).
pub struct FaucetAdmin;

impl Staff for FaucetAdmin {
    fn grants(&self, role: &str, permission: PermissionKey) -> bool {
        oxb_mod_admin::role_grants(role, permission)
    }
}
