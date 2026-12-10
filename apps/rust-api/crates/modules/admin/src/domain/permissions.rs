//! The staff RBAC table (admin.md RBAC, ACC-86): the only source of staff authority. A role
//! grants a fixed list of [`PermissionKey`]s and admin is a strict superset of moderator.

use oxb_kernel_core::enums::{PermissionKey, RoleName};
use oxb_kernel_core::{AppError, codes};

const MODERATOR: &[PermissionKey] = &[
    PermissionKey::UserRead,
    PermissionKey::UserWarn,
    PermissionKey::UserSuspend,
    PermissionKey::BanListRead,
    PermissionKey::SupportRead,
    PermissionKey::SupportReply,
    PermissionKey::MetricsRead,
];

const ADMIN: &[PermissionKey] = &[
    PermissionKey::UserRead,
    PermissionKey::UserWarn,
    PermissionKey::UserSuspend,
    PermissionKey::BanListRead,
    PermissionKey::SupportRead,
    PermissionKey::SupportReply,
    PermissionKey::MetricsRead,
    PermissionKey::UserReadPrivate,
    PermissionKey::UserBan,
    PermissionKey::UserRestore,
    PermissionKey::BanListWrite,
    PermissionKey::RevenueRead,
    PermissionKey::AuditRead,
    PermissionKey::AppConfigWrite,
    PermissionKey::AdminWrite,
    PermissionKey::CampaignWrite,
    PermissionKey::ExchangeAssetsWrite,
    PermissionKey::ExchangeWalletApprove,
    PermissionKey::ExchangeLedgerRead,
    PermissionKey::ExchangeLedgerAdjust,
    PermissionKey::ExchangeFaucetGrant,
    PermissionKey::ExchangeMarketsWrite,
    PermissionKey::ExchangeRiskRead,
    PermissionKey::ExchangeCopyWrite,
    PermissionKey::ExchangeBinaryWrite,
];

/// The role of a stored name; `None` for an unknown one (which grants nothing).
pub fn role(name: &str) -> Option<RoleName> {
    RoleName::ALL.iter().copied().find(|r| r.as_str() == name)
}

/// The permissions `role` grants, in a fixed order.
pub fn role_permissions(role: RoleName) -> &'static [PermissionKey] {
    match role {
        RoleName::Moderator => MODERATOR,
        RoleName::Admin => ADMIN,
    }
}

/// The permissions of a stored role name, as strings (the `permissions` of `adminMe`).
pub fn permission_names(role_name: &str) -> Vec<String> {
    role(role_name)
        .map(role_permissions)
        .unwrap_or_default()
        .iter()
        .map(|p| p.as_str().to_owned())
        .collect()
}

/// Whether the stored role name grants `perm`.
pub fn grants(role_name: &str, perm: PermissionKey) -> bool {
    role(role_name).is_some_and(|r| role_permissions(r).contains(&perm))
}

/// A refused staff call: what the caller audits before answering [`Denied::error`].
#[derive(Debug, Clone, PartialEq)]
pub struct Denied {
    /// Operation.
    pub operation: String,
    /// Required.
    pub required: Vec<String>,
}

impl Denied {
    /// The `after_state` of the `permission_denied` audit row.
    pub fn after_state(&self) -> serde_json::Value {
        serde_json::json!({ "operation": self.operation, "required": self.required })
    }

    /// 403 `PERMISSION_REQUIRED`.
    pub fn error(&self) -> AppError {
        AppError::forbidden(codes::PERMISSION_REQUIRED, "")
    }
}

/// Ok when `role_name` grants every one of `perms`, otherwise the [`Denied`] to audit (every
/// permission is required).
pub fn require_permissions(
    role_name: &str,
    operation: &str,
    perms: &[PermissionKey],
) -> Result<(), Denied> {
    if perms.iter().all(|p| grants(role_name, *p)) {
        return Ok(());
    }
    Err(Denied {
        operation: operation.to_owned(),
        required: perms.iter().map(|p| p.as_str().to_owned()).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxb_kernel_core::enums::{PermissionKey as P, RoleName};

    // packages/core ROLE_PERMISSIONS, in order
    const CORE_MODERATOR: [P; 7] = [
        P::UserRead,
        P::UserWarn,
        P::UserSuspend,
        P::BanListRead,
        P::SupportRead,
        P::SupportReply,
        P::MetricsRead,
    ];
    const CORE_ADMIN_EXTRA: [P; 18] = [
        P::UserReadPrivate,
        P::UserBan,
        P::UserRestore,
        P::BanListWrite,
        P::RevenueRead,
        P::AuditRead,
        P::AppConfigWrite,
        P::AdminWrite,
        P::CampaignWrite,
        P::ExchangeAssetsWrite,
        P::ExchangeWalletApprove,
        P::ExchangeLedgerRead,
        P::ExchangeLedgerAdjust,
        P::ExchangeFaucetGrant,
        P::ExchangeMarketsWrite,
        P::ExchangeRiskRead,
        P::ExchangeCopyWrite,
        P::ExchangeBinaryWrite,
    ];

    #[test]
    fn rbac_table_matches_core() {
        assert_eq!(role_permissions(RoleName::Moderator), CORE_MODERATOR);
        let mut admin = CORE_MODERATOR.to_vec();
        admin.extend(CORE_ADMIN_EXTRA);
        assert_eq!(role_permissions(RoleName::Admin), admin.as_slice());
        for p in role_permissions(RoleName::Moderator) {
            assert!(role_permissions(RoleName::Admin).contains(p));
        }
        assert!(
            role_permissions(RoleName::Admin).len() > role_permissions(RoleName::Moderator).len()
        );
    }

    #[test]
    fn require_permissions_rules() {
        assert!(require_permissions("admin", "op", &[P::AuditRead, P::UserBan]).is_ok());
        assert!(require_permissions("moderator", "op", &[P::UserRead, P::MetricsRead]).is_ok());
        let d = require_permissions("moderator", "adminAuditLog", &[P::AuditRead]).unwrap_err();
        assert_eq!(d.operation, "adminAuditLog");
        assert_eq!(d.required, vec!["audit:read".to_owned()]);
        assert_eq!(d.error().code(), "PERMISSION_REQUIRED");
        // every permission is required
        assert!(require_permissions("moderator", "op", &[P::UserRead, P::AuditRead]).is_err());
        // an unknown role grants nothing
        assert!(require_permissions("owner", "op", &[P::UserRead]).is_err());
        assert!(permission_names("owner").is_empty());
        assert_eq!(d.after_state()["operation"], "adminAuditLog");
    }
}
