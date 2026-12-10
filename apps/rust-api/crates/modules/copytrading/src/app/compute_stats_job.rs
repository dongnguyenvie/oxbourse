//! `copytrading.compute-stats` (CPY-4, CPY-8).

use oxb_infra_queue::{JobError, JobResult};
use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{CopierBook, UseCases};
use crate::domain::stats::{self, EquityPoint, Period};
use crate::infra::{self, StatsWrite};

impl UseCases {
    /// Recomputes the stats of every lead portfolio (CPY-4): records today's equity, then writes
    /// the four period rows from the portfolio account's daily fills and equity series, with the AUM and
    /// copier count of the copy book. Idempotent: a tick can run twice and the second run only
    /// rewrites the same rows (ENG-588). One portfolio failing is logged and does not stop the
    /// others; the job then fails so the queue retries it (ENG-588).
    pub async fn run_compute_stats(&self) -> JobResult {
        let portfolios = infra::all_portfolio_members(self.db.conn())
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        let mut failed = 0_usize;
        for (portfolio, _member) in portfolios {
            if let Err(e) = self.compute_stats_of(portfolio).await {
                failed += 1;
                tracing::error!(error = %e, %portfolio, "copytrading: compute stats failed");
            }
        }
        if failed > 0 {
            return Err(JobError::retry(format!("{failed} portfolios failed")));
        }
        Ok(())
    }

    /// AUM and copier count of a portfolio's active copy wallets (CPY-4).
    async fn copier_book(&self, portfolio: Uuid) -> Result<CopierBook, AppError> {
        let wallets = infra::copy_wallets::active_of_portfolio(self.db.conn(), portfolio).await?;
        let aum = self.stats.wallets_equity(&wallets).await?;
        Ok(CopierBook {
            aum: i64::try_from(aum).map_err(|_| AppError::internal("copier AUM out of range"))?,
            copiers: i32::try_from(wallets.len())
                .map_err(|_| AppError::internal("copier count out of range"))?,
        })
    }

    async fn compute_stats_of(&self, portfolio: Uuid) -> Result<(), AppError> {
        let now = self.clock.now();
        let today = now.date_naive();
        let equity_now = self.stats.equity(portfolio).await?;
        infra::upsert_equity(self.db.conn(), portfolio, today, equity_now, now).await?;
        let days = self.stats.daily_facts(portfolio).await?;
        let book = self.copier_book(portfolio).await?;
        let equity: Vec<EquityPoint> = infra::equity_since(
            self.db.conn(),
            portfolio,
            chrono::DateTime::UNIX_EPOCH.date_naive(),
        )
        .await?
        .into_iter()
        .map(|(day, equity)| EquityPoint { day, equity })
        .collect();
        let trading_days = stats::trading_days(&days);
        for period in Period::ALL {
            let s = stats::compute(period, today, &days, &equity);
            infra::upsert_stats(
                self.db.conn(),
                &StatsWrite {
                    portfolio_id: portfolio,
                    period: period.as_str(),
                    roi_bps: s.roi_bps,
                    pnl: s.pnl,
                    mdd_bps: s.mdd_bps,
                    win_rate_bps: s.win_rate_bps,
                    closed_trades: s.closed_trades,
                    aum: book.aum,
                    copiers: book.copiers,
                    trading_days,
                    computed_at: now,
                },
            )
            .await?;
        }
        Ok(())
    }
}

// Tested on Postgres in `crates/app/tests/copytrading_flows.rs` (`compute_stats_is_idempotent_with_the_copy_book` and `stats_come_from_the_portfolio_account`, OXB-9.11).
