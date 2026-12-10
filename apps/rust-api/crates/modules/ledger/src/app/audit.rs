//! Staff permission check and audit rows of the staff ledger operations (XAD-1, XAD-31).

use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_db::Tx;
use oxb_kernel_http::{AdminPrincipal, GuardState, StaffCall};
use oxb_mod_admin_port::StaffAction;
use serde_json::Value;

use super::UseCases;

/// The admin and the client of a staff request, for the audit log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    pub ip: String,
    pub user_agent: String,
    pub request_id: String,
}

use oxb_kernel_core::validate::non_empty;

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

    /// Writes the audit row of a change inside the change's transaction.
    #[allow(clippy::too_many_arguments, reason = "the columns of one audit row")]
    pub(super) async fn record(
        &self,
        tx: &mut Tx<'_>,
        actor_id: &str,
        action: &str,
        entity_type: &str,
        entity_id: &str,
        before: Option<Value>,
        after: Option<Value>,
        meta: &Meta,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                tx,
                StaffAction {
                    actor_id: actor_id.to_owned(),
                    action: action.to_owned(),
                    entity_type: entity_type.to_owned(),
                    entity_id: Some(entity_id.to_owned()),
                    target_user_id: None,
                    before,
                    after,
                    request_id: non_empty(&meta.request_id),
                    ip: non_empty(&meta.ip),
                    user_agent: non_empty(&meta.user_agent),
                },
            )
            .await
    }
}
