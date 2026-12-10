//! `copytrading.settle-profit-shares` (CPY-31): the daily settlement of profit shares at 00:00 UTC.

use chrono::Duration;
use oxb_infra_queue::{JobError, JobResult};

use super::{UseCases, member_lock};
use crate::domain::copy_wallet::WalletStatus;
use crate::domain::profit_share;
use crate::infra::{mirrors, profit_shares};

/// Wallets read per page.
const PAGE: i64 = 500;

impl UseCases {
    /// The run of `copytrading.settle-profit-shares`: settles the UTC day that ended before the
    /// tick for every copy wallet that is `active`, `stopped` or `unfollowing` (CPY-31). Each
    /// wallet settles in its own transaction under the copier's lock, so one failure never
    /// blocks the others; a failed wallet makes the run retry. Idempotent: a settled period is
    /// skipped, so a replayed or retried tick pays nothing twice (ENG-588).
    pub async fn run_settle_profit_shares(&self) -> JobResult {
        let now = self.clock.now();
        let period = profit_share::daily_period((now - Duration::days(1)).date_naive());
        let mut after = None;
        let mut failed = 0_usize;
        loop {
            let page = profit_shares::daily_wallets(self.db.conn(), after, PAGE)
                .await
                .map_err(|e| JobError::retry(e.to_string()))?;
            let Some(&(last, _)) = page.last() else {
                break;
            };
            for (wallet, copier) in page {
                if let Err(e) = self.settle_daily(wallet, copier, &period).await {
                    failed += 1;
                    tracing::warn!(member_id = %wallet, error = %e, "copytrading: profit share settlement failed");
                }
            }
            after = Some(last);
        }
        if failed > 0 {
            return Err(JobError::retry(format!(
                "{failed} copy wallets not settled for {period}"
            )));
        }
        Ok(())
    }

    /// The daily settlement of one wallet, in its own transaction.
    async fn settle_daily(
        &self,
        wallet: uuid::Uuid,
        copier: uuid::Uuid,
        period: &str,
    ) -> Result<(), oxb_kernel_core::AppError> {
        let mut tx = self.db.begin().await?;
        tx.advisory_lock(member_lock(copier)).await?;
        // The status is read again under the lock: a wallet closed or detached since the page
        // was read is not settled here (CPY-33).
        let status = profit_shares::target_for_update(tx.conn(), wallet)
            .await?
            .and_then(|t| WalletStatus::parse(&t.status));
        if matches!(
            status,
            Some(WalletStatus::Active | WalletStatus::Stopped | WalletStatus::Unfollowing)
        ) {
            // The share's transfer sweeps the wallet's free futures funds: while a copy is in
            // flight they hold its margin, so the wallet settles on the retry (CPY-27, CPY-33).
            if mirrors::copy_in_flight(tx.conn(), wallet).await? {
                tx.rollback().await?;
                return Err(oxb_kernel_core::AppError::internal(
                    "a copy of the wallet is in flight",
                ));
            }
            self.settle_profit_share(&mut tx, wallet, period, self.clock.now())
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

// Tested on Postgres in `crates/app/tests/copytrading_flows.rs` (`profit_share_with_a_high_water_mark` and `detach_takes_the_last_share`, OXB-9.11).
