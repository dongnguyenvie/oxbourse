use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{CopyWallet, UseCases, member_lock};
use crate::domain::copy_wallet::{Controls, CopyMode, WalletStatus};
use crate::infra::copy_wallets::{self, WalletControls};

/// The result of `updateMyCopyWallet`.
pub type UpdateMyCopyWallet = CopyWallet;

/// What `updateMyCopyWallet` takes (CPY-11..CPY-13): a field left out stays, 0 turns a control
/// off (leverage 0 follows the lead's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateMyCopyWalletInput {
    pub copier_id: Uuid,
    pub portfolio_id: Uuid,
    pub mode: Option<CopyMode>,
    pub fixed_margin: Option<i64>,
    pub leverage: Option<i32>,
    pub take_profit_bps: Option<i32>,
    pub stop_loss_bps: Option<i32>,
    pub max_loss_bps: Option<i32>,
}

impl UseCases {
    /// Changes the copy controls of an active wallet; a change applies to orders mirrored after it
    /// (CPY-11..CPY-13). Moving to `fixed_ratio` drops the fixed margin.
    ///
    /// # Errors
    /// 422 `VALIDATION_FAILED`, 404 no open copy wallet, 409 `COPY_NOT_ACTIVE`, a database error.
    pub async fn update_my_copy_wallet(
        &self,
        input: UpdateMyCopyWalletInput,
    ) -> Result<UpdateMyCopyWallet, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        tx.advisory_lock(member_lock(input.copier_id)).await?;
        let Some(w) =
            copy_wallets::open_wallet_for_update(tx.conn(), input.copier_id, input.portfolio_id)
                .await?
        else {
            tx.rollback().await?;
            return Err(AppError::not_found("no copy wallet on this portfolio"));
        };
        if w.status != WalletStatus::Active.as_str() {
            tx.rollback().await?;
            return Err(AppError::conflict(
                oxb_kernel_core::codes::COPY_NOT_ACTIVE,
                "the copy wallet no longer copies",
            ));
        }
        let mode = input
            .mode
            .or_else(|| CopyMode::parse(&w.mode))
            .unwrap_or(CopyMode::FixedRatio);
        let fixed_margin = match mode {
            CopyMode::FixedAmount => input.fixed_margin.or(w.fixed_margin),
            CopyMode::FixedRatio => input.fixed_margin,
        };
        let controls = Controls {
            mode,
            fixed_margin,
            leverage: input.leverage.unwrap_or(w.leverage),
            take_profit_bps: input.take_profit_bps.unwrap_or(w.take_profit_bps),
            stop_loss_bps: input.stop_loss_bps.unwrap_or(w.stop_loss_bps),
            max_loss_bps: input.max_loss_bps.unwrap_or(w.max_loss_bps),
        };
        let bad = controls.problems("body");
        if !bad.is_empty() {
            tx.rollback().await?;
            return Err(AppError::validation(bad));
        }
        let row = copy_wallets::update_controls(
            tx.conn(),
            w.id,
            &WalletControls {
                mode: controls.mode.as_str(),
                fixed_margin: controls.fixed_margin,
                leverage: controls.leverage,
                take_profit_bps: controls.take_profit_bps,
                stop_loss_bps: controls.stop_loss_bps,
                max_loss_bps: controls.max_loss_bps,
                updated_at: now,
            },
        )
        .await?;
        let nickname = copy_wallets::portfolio_nickname(tx.conn(), row.portfolio_id).await?;
        let available = self
            .accounts
            .available(&mut tx, row.id, row.asset_id)
            .await?;
        tx.commit().await?;
        Ok(CopyWallet::of(row, nickname, available))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: updateMyCopyWallet rules (CPY-11..CPY-13)"]
    fn update_my_copy_wallet_rules() {}
}
