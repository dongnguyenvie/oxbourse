//! Staff permission check and audit rows of the admin operations (CPY-50).

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_db::Tx;
use oxb_kernel_http::AdminPrincipal;
use oxb_mod_admin_port::{
    ACTION_PERMISSION_DENIED, ENTITY_ADMIN_ACCOUNT, StaffAction, require_permissions,
};
use uuid::Uuid;

use super::UseCases;

/// The audit row of a staff action, written in the caller's transaction (ENG-583; `oxb_app`
/// forwards to the admin `AuditProvider`).
#[async_trait]
pub trait Audit: Send + Sync {
    async fn record(&self, tx: &mut Tx<'_>, action: StaffAction) -> Result<(), AppError>;
}

/// The client of a staff request, for the audit log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    pub ip: String,
    pub user_agent: String,
    pub request_id: String,
}

/// The audit `entity_type` of a lead application.
pub(crate) const ENTITY_APPLICATION: &str = "CopyLeadApplication";
/// The audit `entity_type` of a lead portfolio.
pub(crate) const ENTITY_PORTFOLIO: &str = "CopyLeadPortfolio";

fn non_empty(s: &str) -> Option<String> {
    (!s.is_empty()).then(|| s.to_owned())
}

/// The staff account id as a uuid.
pub(crate) fn staff_id(admin: &AdminPrincipal) -> Result<Uuid, AppError> {
    admin
        .admin_id
        .parse()
        .map_err(|_| AppError::internal("staff id is not a uuid"))
}

/// One audited staff action on a lead application or portfolio.
pub(crate) struct Audited<'a> {
    pub staff: &'a AdminPrincipal,
    pub meta: &'a Meta,
    pub action: &'a str,
    pub entity_type: &'a str,
    pub entity_id: Uuid,
    pub target_member: Uuid,
    pub before: serde_json::Value,
    pub after: serde_json::Value,
}

impl UseCases {
    /// Refuses with 403 `PERMISSION_REQUIRED` unless the role of `admin` grants `perm`, writing
    /// the `permission_denied` row first; a failed write never changes the answer.
    pub async fn require(
        &self,
        admin: &AdminPrincipal,
        meta: &Meta,
        operation: &str,
        perm: PermissionKey,
    ) -> Result<(), AppError> {
        let Err(denied) = require_permissions(&admin.role, operation, &[perm]) else {
            return Ok(());
        };
        let write = async {
            let mut tx = self.db.begin().await?;
            let r = self
                .audit
                .record(
                    &mut tx,
                    StaffAction {
                        actor_id: admin.admin_id.clone(),
                        action: ACTION_PERMISSION_DENIED.to_owned(),
                        entity_type: ENTITY_ADMIN_ACCOUNT.to_owned(),
                        entity_id: Some(admin.admin_id.clone()),
                        after: Some(denied.after_state()),
                        request_id: non_empty(&meta.request_id),
                        ip: non_empty(&meta.ip),
                        user_agent: non_empty(&meta.user_agent),
                        ..StaffAction::default()
                    },
                )
                .await;
            match r {
                Ok(()) => tx.commit().await.map_err(AppError::from),
                Err(e) => {
                    let _ = tx.rollback().await;
                    Err(e)
                }
            }
        };
        if let Err(e) = write.await {
            tracing::warn!(error = %e, "copytrading: permission_denied audit not written");
        }
        Err(denied.error())
    }

    /// Writes the audit row of a staff action in the caller's transaction (CPY-50): the reason
    /// is part of the `after` state.
    pub(crate) async fn record(&self, tx: &mut Tx<'_>, a: Audited<'_>) -> Result<(), AppError> {
        self.audit
            .record(
                tx,
                StaffAction {
                    actor_id: a.staff.admin_id.clone(),
                    action: a.action.to_owned(),
                    entity_type: a.entity_type.to_owned(),
                    entity_id: Some(a.entity_id.to_string()),
                    target_user_id: Some(a.target_member.to_string()),
                    before: Some(a.before),
                    after: Some(a.after),
                    request_id: non_empty(&a.meta.request_id),
                    ip: non_empty(&a.meta.ip),
                    user_agent: non_empty(&a.meta.user_agent),
                },
            )
            .await
    }
}

/// Longest staff reason.
pub const REASON_MAX: usize = 500;

/// A staff reason: trimmed, 1 to 500 characters.
pub(crate) fn reason(raw: &str) -> Result<String, AppError> {
    let t = raw.trim();
    if t.is_empty() || t.chars().count() > REASON_MAX {
        return Err(AppError::validation([oxb_kernel_core::FieldError::new(
            "body.reason",
            "expected 1 to 500 characters",
        )]));
    }
    Ok(t.to_owned())
}
