use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_http::AdminPrincipal;
use uuid::Uuid;

use super::admin_lead_portfolios::AdminLeadPortfolio;
use super::audit::{Audited, ENTITY_APPLICATION, Meta, reason, staff_id};
use super::{UseCases, member_lock};
use crate::infra::{self, moderation};

/// What `adminApproveLeadApplication` returns: the new portfolio.
pub type AdminApproveLeadApplication = AdminLeadPortfolio;

/// What `adminApproveLeadApplication` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminApproveLeadApplicationInput {
    pub id: Uuid,
    /// An optional note shown to the applicant.
    pub reason: Option<String>,
}

const ACTION: &str = "copy.lead_application.approve";

impl UseCases {
    /// Approves a pending application: creates the member's lead portfolio with the CPY-3
    /// defaults through `infra::approve_application`, and writes the audit row, in one
    /// transaction (CPY-50).
    ///
    /// # Errors
    /// 403 `PERMISSION_REQUIRED`, 422 `VALIDATION_FAILED`, 404, 409 `LEAD_APPLICATION_DECIDED`,
    /// `LEAD_ALREADY`, `LEAD_NICKNAME_TAKEN`, a database error.
    pub async fn admin_approve_lead_application(
        &self,
        admin: &AdminPrincipal,
        meta: &Meta,
        input: AdminApproveLeadApplicationInput,
    ) -> Result<AdminApproveLeadApplication, AppError> {
        self.require(
            admin,
            meta,
            "adminApproveLeadApplication",
            PermissionKey::ExchangeCopyWrite,
        )
        .await?;
        let staff = staff_id(admin)?;
        let note = input.reason.as_deref().map(reason).transpose()?;
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        let Some(app) = moderation::application_for_update(tx.conn(), input.id).await? else {
            tx.rollback().await?;
            return Err(AppError::not_found("no such application"));
        };
        let member = app.application.member_id;
        if app.application.status != "pending" {
            tx.rollback().await?;
            return Err(AppError::conflict(
                codes::LEAD_APPLICATION_DECIDED,
                "the application is already decided",
            ));
        }
        tx.advisory_lock(member_lock(member)).await?;
        if infra::portfolio_of(tx.conn(), member).await?.is_some() {
            tx.rollback().await?;
            return Err(AppError::conflict(
                codes::LEAD_ALREADY,
                "the member already is a lead trader",
            ));
        }
        if infra::nickname_taken(tx.conn(), &app.application.nickname, member).await? {
            tx.rollback().await?;
            return Err(AppError::conflict(
                codes::LEAD_NICKNAME_TAKEN,
                "the nickname is taken",
            ));
        }
        let Some(portfolio) =
            infra::approve_application(tx.conn(), input.id, Uuid::now_v7(), staff, now).await?
        else {
            tx.rollback().await?;
            return Err(AppError::conflict(
                codes::LEAD_APPLICATION_DECIDED,
                "the application is already decided",
            ));
        };
        if let Some(note) = &note {
            moderation::set_application_reason(tx.conn(), input.id, note).await?;
        }
        self.record(
            &mut tx,
            Audited {
                staff: admin,
                meta,
                action: ACTION,
                entity_type: ENTITY_APPLICATION,
                entity_id: input.id,
                target_member: member,
                before: serde_json::json!({ "status": "pending" }),
                after: serde_json::json!({
                    "status": "approved",
                    "portfolioId": portfolio.id,
                    "reason": note,
                }),
            },
        )
        .await?;
        tx.commit().await?;
        Ok(moderation::AdminPortfolioRow {
            portfolio,
            moderation_reason: None,
        }
        .into())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: adminApproveLeadApplication rules (CPY-50)"]
    fn admin_approve_lead_application_rules() {}
}
