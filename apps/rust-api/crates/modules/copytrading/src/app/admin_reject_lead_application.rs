use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_http::AdminPrincipal;
use uuid::Uuid;

use super::UseCases;
use super::admin_lead_applications::AdminLeadApplication;
use super::audit::{Audited, ENTITY_APPLICATION, Meta, reason, staff_id};
use crate::infra::moderation;

/// What `adminRejectLeadApplication` returns.
pub type AdminRejectLeadApplication = AdminLeadApplication;

/// What `adminRejectLeadApplication` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminRejectLeadApplicationInput {
    pub id: Uuid,
    /// Shown to the applicant (1 to 500 characters).
    pub reason: String,
}

const ACTION: &str = "copy.lead_application.reject";

impl UseCases {
    /// Rejects a pending application with a reason the applicant sees, and writes the audit row
    /// (CPY-50).
    ///
    /// # Errors
    /// 403 `PERMISSION_REQUIRED`, 422 `VALIDATION_FAILED`, 404, 409 `LEAD_APPLICATION_DECIDED`,
    /// a database error.
    pub async fn admin_reject_lead_application(
        &self,
        admin: &AdminPrincipal,
        meta: &Meta,
        input: AdminRejectLeadApplicationInput,
    ) -> Result<AdminRejectLeadApplication, AppError> {
        self.require(
            admin,
            meta,
            "adminRejectLeadApplication",
            PermissionKey::ExchangeCopyWrite,
        )
        .await?;
        let staff = staff_id(admin)?;
        let note = reason(&input.reason)?;
        let mut tx = self.db.begin().await?;
        let Some(row) =
            moderation::reject_application(tx.conn(), input.id, &note, staff, self.clock.now())
                .await?
        else {
            let exists = moderation::application_for_update(tx.conn(), input.id)
                .await?
                .is_some();
            tx.rollback().await?;
            return Err(if exists {
                AppError::conflict(
                    codes::LEAD_APPLICATION_DECIDED,
                    "the application is already decided",
                )
            } else {
                AppError::not_found("no such application")
            });
        };
        self.record(
            &mut tx,
            Audited {
                staff: admin,
                meta,
                action: ACTION,
                entity_type: ENTITY_APPLICATION,
                entity_id: input.id,
                target_member: row.application.member_id,
                before: serde_json::json!({ "status": "pending" }),
                after: serde_json::json!({ "status": "rejected", "reason": note }),
            },
        )
        .await?;
        tx.commit().await?;
        Ok(row.into())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminRejectLeadApplication rules (CPY-50)"]
    fn admin_reject_lead_application_rules() {}
}
