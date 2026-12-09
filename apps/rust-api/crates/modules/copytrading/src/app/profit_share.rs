//! Profit-share settlement with a high-water mark (CPY-30..CPY-34): one settlement of one copy
//! wallet, on the caller's transaction. The daily job (`settle_profit_shares_job.rs`) and the
//! close of a wallet (`unfollow_lead_trader.rs`) call it.

use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_db::Tx;
use uuid::Uuid;

use super::UseCases;
use crate::domain::profit_share::{self, Settlement};
use crate::infra::profit_shares::{self, NewProfitShare};

impl UseCases {
    /// Settles the profit share of the copy wallet `wallet_id` for `period` (CPY-31): when the
    /// wallet's realized funds stand above its high-water mark, the lead trader's share moves
    /// from the copy wallet to the lead trader's futures wallet in one `transfer` entry keyed
    /// `copy-share:<portfolioId>:<copierId>:<period>`, the settlement is recorded and the mark
    /// moves up to the funds left. Nothing happens when the period is already settled or there
    /// is no profit above the mark. The caller holds the copier's lock (`member_lock`).
    /// Returns the share paid, minor units.
    ///
    /// # Errors
    /// 404 when the wallet does not exist, a database error.
    pub(crate) async fn settle_profit_share(
        &self,
        tx: &mut Tx<'_>,
        wallet_id: Uuid,
        period: &str,
        now: DateTime<Utc>,
    ) -> Result<i64, AppError> {
        let Some(target) = profit_shares::target_for_update(tx.conn(), wallet_id).await? else {
            return Err(AppError::not_found("no such copy wallet"));
        };
        if profit_shares::settled(tx.conn(), target.portfolio_id, target.copier_id, period).await? {
            return Ok(0);
        }
        let funds = self
            .accounts
            .available(tx, target.wallet_id, target.asset_id)
            .await?;
        // Funds beyond i64 cannot occur on a wallet funded in i64 minor units; clamp to be safe.
        let equity = i64::try_from(funds.max(0)).unwrap_or(i64::MAX);
        let Some(Settlement {
            profit,
            share,
            hwm_after,
        }) = profit_share::settle(equity, target.high_water_mark, target.rate_bps)
        else {
            return Ok(0);
        };
        if share > 0 {
            // `refund` moves funds out of the copy wallet to a member's futures wallet: here the
            // lead trader's.
            self.accounts
                .refund(
                    tx,
                    target.lead_id,
                    target.wallet_id,
                    target.asset_id,
                    share,
                    &profit_share::entry_key(target.portfolio_id, target.copier_id, period),
                )
                .await?;
        }
        profit_shares::insert(
            tx.conn(),
            &NewProfitShare {
                id: ids::new(),
                target: &target,
                period,
                equity,
                profit,
                share,
                hwm_after,
                now,
            },
        )
        .await?;
        Ok(share)
    }
}
