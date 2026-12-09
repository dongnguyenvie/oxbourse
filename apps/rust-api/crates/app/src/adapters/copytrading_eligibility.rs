//! `oxb_mod_copytrading` reads the account age, the futures wallet and the closed futures trades
//! of an applicant (CPY-1, ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Db, DbError};
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_copytrading::app::{LeadEligibility, LeadFacts};
use oxb_mod_ledger::infra::history::{self, BalanceFilter};
use uuid::Uuid;

/// The users table, the ledger balances and the futures fills as the copytrading module's
/// [`LeadEligibility`].
pub struct CopytradingEligibility {
    db: Db,
    assets: Arc<AssetsReader>,
}

impl CopytradingEligibility {
    /// The readers on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            db: deps.db.clone(),
            assets: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
        }
    }

    /// Whole USDT in the futures wallet, rounded down; 0 when there is no USDT asset or balance.
    async fn futures_usdt_units(&self, member: Uuid) -> Result<i64, AppError> {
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
        let scale = u32::try_from(usdt.scale).unwrap_or(0);
        let units = minor / 10_i128.pow(scale);
        Ok(i64::try_from(units).unwrap_or(i64::MAX))
    }
}

#[async_trait]
impl LeadEligibility for CopytradingEligibility {
    async fn facts(&self, member: Uuid) -> Result<LeadFacts, AppError> {
        let created: Option<DateTime<Utc>> =
            sqlx::query_scalar("SELECT created_at FROM users WHERE id = $1")
                .bind(member)
                .fetch_optional(&mut *self.db.conn().acquire().await.map_err(AppError::from)?)
                .await
                .map_err(DbError::from_sqlx)?;
        // A fill that realized profit or loss closed (part of) a position.
        let closed_trades: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM futures_trades WHERE (maker_member_id = $1 \
             AND maker_realized_pnl <> 0) OR (taker_member_id = $1 AND taker_realized_pnl <> 0)",
        )
        .bind(member)
        .fetch_one(&mut *self.db.conn().acquire().await.map_err(AppError::from)?)
        .await
        .map_err(DbError::from_sqlx)?;
        Ok(LeadFacts {
            account_created_at: created.ok_or_else(|| AppError::not_found("no such member"))?,
            futures_balance_units: self.futures_usdt_units(member).await?,
            closed_trades,
        })
    }
}
