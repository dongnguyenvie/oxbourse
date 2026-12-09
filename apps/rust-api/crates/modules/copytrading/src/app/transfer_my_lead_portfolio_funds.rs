use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, FieldError, codes};
use uuid::Uuid;

use super::UseCases;
use crate::domain::lead_desk::{self, Direction};
use crate::infra::copy_wallets;
use crate::infra::lead_transfers::{self, TransferRow};

/// A transfer of the lead between their futures wallet and the portfolio's account (CPY-70).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeadTransfer {
    pub id: Uuid,
    pub direction: Direction,
    pub asset_id: Uuid,
    /// Minor units.
    pub amount: i64,
    pub created_at: DateTime<Utc>,
}

impl From<TransferRow> for LeadTransfer {
    fn from(r: TransferRow) -> Self {
        Self {
            id: r.id,
            direction: Direction::parse(&r.direction).unwrap_or(Direction::In),
            asset_id: r.asset_id,
            amount: r.amount,
            created_at: r.created_at,
        }
    }
}

/// What `transferMyLeadPortfolioFunds` returns.
pub type TransferMyLeadPortfolioFunds = LeadTransfer;

/// What `transferMyLeadPortfolioFunds` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransferMyLeadPortfolioFundsInput {
    pub member_id: Uuid,
    pub direction: Direction,
    /// Minor units of USDT, above zero.
    pub amount: i64,
    /// The caller's `Idempotency-Key` (XAP-2).
    pub idempotency_key: String,
}

impl UseCases {
    /// Moves funds between the lead's futures wallet and the portfolio's futures account in one
    /// balanced `transfer` entry keyed `copy-lead:<portfolioId>:<key>` (CPY-70, LED-20), under the
    /// portfolio row so a follow or another transfer waits. Out of the portfolio, at most what
    /// CPY-71 leaves free. A repeated key returns the first transfer; the same key with another
    /// direction or amount is 409 `IDEMPOTENCY_CONFLICT`.
    ///
    /// # Errors
    /// 404 when the member is not a lead trader, 422 `VALIDATION_FAILED`, 422
    /// `INSUFFICIENT_FUNDS`, 422 `COPY_WITHDRAW_LIMIT`, 409 `IDEMPOTENCY_CONFLICT`, a database error.
    pub async fn transfer_my_lead_portfolio_funds(
        &self,
        input: TransferMyLeadPortfolioFundsInput,
    ) -> Result<TransferMyLeadPortfolioFunds, AppError> {
        if input.amount <= 0 {
            return Err(AppError::validation([FieldError::new(
                "body.amount",
                "expected an amount above 0",
            )]));
        }
        let portfolio = self.my_portfolio(input.member_id).await?;
        let (asset, scale) = self.desk.settlement().await?;
        let mut tx = self.db.begin().await?;
        copy_wallets::portfolio_by_id_for_update(tx.conn(), portfolio.id).await?;
        if let Some(first) =
            lead_transfers::by_key(tx.conn(), portfolio.id, &input.idempotency_key).await?
        {
            tx.rollback().await?;
            if first.direction != input.direction.as_str() || first.amount != input.amount {
                return Err(AppError::conflict(
                    codes::IDEMPOTENCY_CONFLICT,
                    "the idempotency key was used for another transfer",
                ));
            }
            return Ok(first.into());
        }
        if input.direction == Direction::Out {
            let balance = self.desk.balance(portfolio.id, asset).await?;
            let open = copy_wallets::count_open_of_portfolio(tx.conn(), portfolio.id).await?;
            let free = lead_desk::withdrawable(
                balance.available,
                balance.locked,
                balance.unrealized,
                lead_desk::kept_for_copiers(open, scale),
            );
            if i128::from(input.amount) > free {
                tx.rollback().await?;
                return Err(AppError::new(
                    422,
                    codes::COPY_WITHDRAW_LIMIT,
                    format!("at most {free} can leave the lead portfolio now"),
                ));
            }
        }
        let row = TransferRow {
            id: Uuid::now_v7(),
            portfolio_id: portfolio.id,
            member_id: input.member_id,
            direction: input.direction.as_str().to_owned(),
            asset_id: asset,
            amount: input.amount,
            idempotency_key: input.idempotency_key.clone(),
            created_at: self.clock.now(),
        };
        lead_transfers::insert(tx.conn(), &row).await?;
        self.desk
            .transfer(
                &mut tx,
                input.member_id,
                portfolio.id,
                asset,
                input.amount,
                input.direction == Direction::In,
                &format!("copy-lead:{}:{}", portfolio.id, input.idempotency_key),
            )
            .await?;
        tx.commit().await?;
        Ok(row.into())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: transfers are balanced, idempotent and keep CPY-71"]
    fn transfer_my_lead_portfolio_funds_rules() {}
}
