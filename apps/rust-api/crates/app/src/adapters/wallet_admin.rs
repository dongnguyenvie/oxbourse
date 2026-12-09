//! `oxb_mod_wallet` asks which staff role grants a permission (XAD-30, ENG-583).

use oxb_kernel_core::enums::PermissionKey;
use oxb_mod_wallet::Staff;

/// Answers from the admin module's role table (`ROLE_PERMISSIONS`).
pub struct WalletAdmin;

impl Staff for WalletAdmin {
    fn grants(&self, role: &str, permission: PermissionKey) -> bool {
        oxb_mod_admin::role_grants(role, permission)
    }
}
