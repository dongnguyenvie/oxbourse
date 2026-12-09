//! `oxb_mod_copytrading` reads the lead's futures fills and wallet for the public stats (CPY-4,
//! CPY-8, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::NaiveDate;
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Db, DbError};
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_copytrading::app::{CopierBook, DayFacts, StatsSource};
use oxb_mod_ledger::infra::history::{self, BalanceFilter};
use oxb_mod_ledger_port::{Owner, SubBalance};
use uuid::Uuid;

use super::copytrading_mirror::CopyBook;

/// The futures fills, the ledger balances and the copy book as the copytrading module's
/// [`StatsSource`].
pub struct CopytradingStats {
    db: Db,
    assets: Arc<AssetsReader>,
    book: CopyBook,
}

impl CopytradingStats {
    /// The readers on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            db: deps.db.clone(),
            assets: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
            book: CopyBook::new(deps),
        }
    }
}

#[async_trait]
impl StatsSource for CopytradingStats {
    async fn daily_facts(&self, member: Uuid) -> Result<Vec<DayFacts>, AppError> {
        // Both sides of a fill are the member's when it traded with itself: each side counts.
        let rows: Vec<(NaiveDate, i64, i64, i64)> = sqlx::query_as(
            "SELECT day, sum(net)::bigint, count(*) FILTER (WHERE closing)::bigint, \
             count(*) FILTER (WHERE closing AND net > 0)::bigint FROM ( \
               SELECT (created_at AT TIME ZONE 'UTC')::date AS day, \
                      maker_realized_pnl - maker_fee AS net, maker_realized_pnl <> 0 AS closing \
                 FROM futures_trades WHERE maker_member_id = $1 \
               UNION ALL \
               SELECT (created_at AT TIME ZONE 'UTC')::date, \
                      taker_realized_pnl - taker_fee, taker_realized_pnl <> 0 \
                 FROM futures_trades WHERE taker_member_id = $1 \
             ) f GROUP BY day ORDER BY day",
        )
        .bind(member)
        .fetch_all(&mut *self.db.conn().acquire().await.map_err(AppError::from)?)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(rows
            .into_iter()
            .map(|(day, pnl, closed, wins)| DayFacts {
                day,
                pnl,
                closed,
                wins,
            })
            .collect())
    }

    async fn equity(&self, member: Uuid) -> Result<i64, AppError> {
        let assets = self.assets.list().await?;
        let Some(usdt) = assets.iter().find(|a| a.code == "USDT") else {
            return Ok(0);
        };
        let Ok(asset_id) = Uuid::parse_str(&usdt.id) else {
            return Ok(0);
        };
        let groups = history::balance_groups(
            self.db.conn(),
            member,
            &BalanceFilter {
                book: "real",
                wallet_type: Some("futures"),
                asset_id: Some(asset_id),
            },
            None,
            10,
        )
        .await?;
        let minor: i128 = groups
            .iter()
            .map(|g| {
                g.available.parse::<i128>().unwrap_or(0) + g.locked.parse::<i128>().unwrap_or(0)
            })
            .sum();
        Ok(i64::try_from(minor).unwrap_or(i64::MAX))
    }

    /// The active copy wallets of the portfolio: their count and Σ equity (funds account plus the
    /// wallet's own futures account, available and locked), CPY-4, CPY-10.
    async fn copier_book(&self, portfolio: Uuid) -> Result<CopierBook, AppError> {
        let rows: Vec<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT id, asset_id FROM copy_wallets WHERE portfolio_id = $1 AND status = 'active'",
        )
        .bind(portfolio)
        .fetch_all(&mut *self.db.conn().acquire().await.map_err(AppError::from)?)
        .await
        .map_err(DbError::from_sqlx)?;
        let mut tx = self.db.begin().await?;
        let mut aum: i128 = 0;
        for (wallet, asset) in &rows {
            aum += self
                .book
                .balance(
                    &mut tx,
                    CopyBook::funds_owner(*wallet),
                    *asset,
                    SubBalance::Available,
                )
                .await?;
            for sub in [SubBalance::Available, SubBalance::Locked] {
                aum += self
                    .book
                    .balance(&mut tx, Owner::Member(*wallet), *asset, sub)
                    .await?;
            }
        }
        // A read only: nothing it created is kept.
        tx.rollback().await?;
        Ok(CopierBook {
            aum: i64::try_from(aum).unwrap_or(i64::MAX),
            copiers: i32::try_from(rows.len()).unwrap_or(i32::MAX),
        })
    }
}
