use crate::domain::errors;
use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{CopyWallet, UseCases, member_lock};
use crate::domain::Visibility;
use crate::domain::copy_wallet::{Controls, CopyMode, MAX_FOLLOWS};
use crate::infra::copy_wallets::{self, NewCopyWallet};

/// The result of `followLeadTrader`.
pub type FollowLeadTrader = CopyWallet;

/// What `followLeadTrader` takes (CPY-10..CPY-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowLeadTraderInput {
    pub copier_id: Uuid,
    pub portfolio_id: Uuid,
    /// Minor units of USDT moved into the copy wallet.
    pub amount: i64,
    pub mode: CopyMode,
    pub fixed_margin: Option<i64>,
    pub leverage: i32,
    pub take_profit_bps: i32,
    pub stop_loss_bps: i32,
    pub max_loss_bps: i32,
    /// The invite code of a private portfolio.
    pub invite_code: Option<String>,
}

impl UseCases {
    /// Opens a copy wallet on a lead portfolio and funds it from the copier's futures wallet in
    /// one ledger entry (CPY-10): one wallet per (copier, portfolio), at most 10 portfolios per
    /// copier, `maxCopiers` and `minCopyAmount` of the portfolio (CPY-3, CPY-7), the invite code
    /// of a private one.
    ///
    /// # Errors
    /// 422 `VALIDATION_FAILED`, `COPY_AMOUNT_TOO_LOW`, `INSUFFICIENT_FUNDS`; 404 no such
    /// portfolio; 403 `COPY_OWN_PORTFOLIO`, `COPY_INVITE_REQUIRED`; 409 `COPY_PORTFOLIO_SUSPENDED`,
    /// `COPY_ALREADY_FOLLOWING`, `COPY_FOLLOW_LIMIT`, `COPY_PORTFOLIO_FULL`; a database error.
    pub async fn follow_lead_trader(
        &self,
        input: FollowLeadTraderInput,
    ) -> Result<FollowLeadTrader, AppError> {
        let controls = Controls {
            mode: input.mode,
            fixed_margin: input.fixed_margin,
            leverage: input.leverage,
            take_profit_bps: input.take_profit_bps,
            stop_loss_bps: input.stop_loss_bps,
            max_loss_bps: input.max_loss_bps,
        };
        let mut bad = controls.problems("body");
        if input.amount <= 0 {
            bad.push(oxb_kernel_core::FieldError::new(
                "body.amount",
                "expected an amount > 0",
            ));
        }
        if !bad.is_empty() {
            return Err(AppError::validation(bad));
        }
        let asset = self.accounts.settlement_asset().await?;
        let now = self.clock.now();
        let wallet_id = Uuid::now_v7();
        let mut tx = self.db.begin().await?;
        tx.advisory_lock(member_lock(input.copier_id)).await?;
        let Some(portfolio) =
            copy_wallets::portfolio_by_id_for_update(tx.conn(), input.portfolio_id).await?
        else {
            tx.rollback().await?;
            return Err(errors::portfolio_not_found());
        };
        let refuse = if portfolio.member_id == input.copier_id {
            Some(errors::own_portfolio())
        } else if portfolio.status != "active" {
            Some(errors::lead_suspended())
        } else if Visibility::parse(&portfolio.visibility) == Some(Visibility::Private)
            && portfolio.invite_code.as_deref() != input.invite_code.as_deref()
        {
            Some(errors::invite_required())
        } else if copy_wallets::has_open(tx.conn(), input.copier_id, input.portfolio_id).await? {
            Some(errors::already_following())
        } else if copy_wallets::count_open_of_copier(tx.conn(), input.copier_id).await?
            >= MAX_FOLLOWS
        {
            Some(errors::follow_limit())
        } else if copy_wallets::count_open_of_portfolio(tx.conn(), input.portfolio_id).await?
            >= i64::from(portfolio.max_copiers)
        {
            Some(errors::portfolio_full())
        } else if input.amount < portfolio.min_copy_amount {
            Some(errors::amount_too_low())
        } else {
            None
        };
        if let Some(e) = refuse {
            tx.rollback().await?;
            return Err(e);
        }
        let row = copy_wallets::insert_wallet(
            tx.conn(),
            &NewCopyWallet {
                id: wallet_id,
                copier_id: input.copier_id,
                portfolio_id: input.portfolio_id,
                asset_id: asset,
                mode: input.mode.as_str(),
                fixed_margin: input.fixed_margin,
                leverage: input.leverage,
                take_profit_bps: input.take_profit_bps,
                stop_loss_bps: input.stop_loss_bps,
                max_loss_bps: input.max_loss_bps,
                invested: input.amount,
                now,
            },
        )
        .await?;
        self.accounts
            .fund(
                &mut tx,
                input.copier_id,
                wallet_id,
                asset,
                input.amount,
                &format!("copy-fund:{wallet_id}"),
            )
            .await?;
        let view = self.wallet_view(&mut tx, row, portfolio.nickname).await?;
        tx.commit().await?;
        Ok(view)
    }
}

// Tested on Postgres in `crates/app/tests/copytrading_http.rs` (`copy_wallet_lifecycle` and `at_most_ten_follows`, OXB-9.11).
