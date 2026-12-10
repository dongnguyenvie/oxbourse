//! The one transaction every portfolio moderation runs: permission, lock, change, audit (CPY-50).

use crate::domain::errors;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::AdminPrincipal;
use uuid::Uuid;

use super::UseCases;
use super::admin_lead_portfolios::AdminLeadPortfolio;
use super::audit::{Audited, ENTITY_PORTFOLIO, Meta, reason, staff_id};
use crate::domain::DEFAULT_STAFF_MAX_COPIERS;
use crate::infra::moderation::{self, Moderation};

/// A staff change of a lead portfolio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// New copies stop (`suspended`): the fan-out copies only the part of a lead fill that
    /// reduces the lead position, so existing copies still follow the lead's closes; no wallet
    /// is detached (CPY-50).
    Suspend,
    /// Back to `active`.
    Restore,
    /// Hide from or show on the leaderboard.
    Hidden(bool),
    /// A new staff cap on `maxCopiers`.
    Caps(i32),
}

impl Change {
    fn action(self) -> &'static str {
        match self {
            Self::Suspend => "copy.lead_portfolio.suspend",
            Self::Restore => "copy.lead_portfolio.restore",
            Self::Hidden(true) => "copy.lead_portfolio.hide",
            Self::Hidden(false) => "copy.lead_portfolio.show",
            Self::Caps(_) => "copy.lead_portfolio.caps",
        }
    }
}

impl UseCases {
    /// Applies `change` to the portfolio `id` with the staff `reason`, and writes the audit row.
    pub(crate) async fn moderate_portfolio(
        &self,
        admin: &AdminPrincipal,
        meta: &Meta,
        operation: &str,
        id: Uuid,
        raw_reason: &str,
        change: Change,
    ) -> Result<AdminLeadPortfolio, AppError> {
        self.require(admin, meta, operation, PermissionKey::ExchangeCopyWrite)
            .await?;
        staff_id(admin)?;
        let note = reason(raw_reason)?;
        if let Change::Caps(cap) = change
            && !(1..=DEFAULT_STAFF_MAX_COPIERS).contains(&cap)
        {
            return Err(AppError::validation([FieldError::new(
                "body.staffMaxCopiers",
                format!("expected 1 to {DEFAULT_STAFF_MAX_COPIERS}"),
            )]));
        }
        let mut tx = self.db.begin().await?;
        let Some(before) = moderation::portfolio_by_id_for_update(tx.conn(), id).await? else {
            tx.rollback().await?;
            return Err(errors::portfolio_not_found());
        };
        let p = &before.portfolio;
        let after = moderation::moderate_portfolio(
            tx.conn(),
            id,
            &Moderation {
                status: match change {
                    Change::Suspend => Some("suspended"),
                    Change::Restore => Some("active"),
                    _ => None,
                },
                hidden: match change {
                    Change::Hidden(h) => Some(h),
                    _ => None,
                },
                staff_max_copiers: match change {
                    Change::Caps(cap) => Some(cap),
                    _ => None,
                },
                reason: &note,
            },
            self.clock.now(),
        )
        .await?;
        let state = |r: &crate::infra::PortfolioRow| {
            serde_json::json!({
                "status": r.status,
                "hidden": r.hidden,
                "staffMaxCopiers": r.staff_max_copiers,
                "maxCopiers": r.max_copiers,
            })
        };
        let mut after_state = state(&after.portfolio);
        after_state["reason"] = serde_json::Value::String(note);
        self.record(
            &mut tx,
            Audited {
                staff: admin,
                meta,
                action: change.action(),
                entity_type: ENTITY_PORTFOLIO,
                entity_id: id,
                target_member: p.member_id,
                before: state(p),
                after: after_state,
            },
        )
        .await?;
        tx.commit().await?;
        Ok(after.into())
    }
}
