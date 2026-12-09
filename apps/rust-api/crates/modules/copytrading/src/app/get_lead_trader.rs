//! `getLeadTrader` (CPY-4, CPY-43).

use chrono::{DateTime, Duration, NaiveDate, Utc};
use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::UseCases;
use crate::domain::Visibility;
use crate::domain::stats::Period;
use crate::infra::{self, StatsRow};

/// Days of daily equity the lead trader page charts (CPY-41).
pub const EQUITY_CHART_DAYS: i64 = 90;

/// The stats of one period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsLine {
    pub period: Period,
    pub roi_bps: i64,
    pub pnl: i64,
    pub mdd_bps: i32,
    pub win_rate_bps: i32,
    pub closed_trades: i64,
}

/// The public page of a lead trader: profile, stats of every period and the daily equity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GetLeadTrader {
    pub portfolio_id: Uuid,
    pub nickname: String,
    pub bio: String,
    pub avatar_file_id: Option<Uuid>,
    pub profit_share_bps: i32,
    pub max_copiers: i32,
    /// Minor units of USDT.
    pub min_copy_amount: i64,
    /// `active` or `suspended`.
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub trading_days: i32,
    pub aum: i64,
    pub copiers: i32,
    /// `None` until the first stats run.
    pub computed_at: Option<DateTime<Utc>>,
    pub stats: Vec<StatsLine>,
    /// Daily equity of the last 90 days, oldest first, minor units.
    pub equity: Vec<(NaiveDate, i64)>,
}

impl UseCases {
    /// The public page of a lead trader (CPY-4). A private portfolio or one staff hid (CPY-50) is
    /// visible to its owner only. Copiers' identities are never part of it.
    ///
    /// # Errors
    /// 404 when there is no such portfolio or it is private or hidden and the caller is not its owner.
    pub async fn get_lead_trader(
        &self,
        caller: Uuid,
        portfolio_id: Uuid,
    ) -> Result<GetLeadTrader, AppError> {
        let p = infra::portfolio_by_id(self.db.conn(), portfolio_id)
            .await?
            .filter(|p| {
                p.member_id == caller
                    || (p.visibility == Visibility::Public.as_str() && !p.hidden)
            })
            .ok_or_else(|| AppError::not_found("no such lead trader"))?;
        let rows = infra::stats_of(self.db.conn(), portfolio_id).await?;
        let since = self.clock.now().date_naive() - Duration::days(EQUITY_CHART_DAYS - 1);
        let equity = infra::equity_since(self.db.conn(), portfolio_id, since).await?;
        let any: Option<&StatsRow> = rows.first();
        let stats = Period::ALL
            .into_iter()
            .filter_map(|period| {
                rows.iter()
                    .find(|r| r.period == period.as_str())
                    .map(|r| StatsLine {
                        period,
                        roi_bps: r.roi_bps,
                        pnl: r.pnl,
                        mdd_bps: r.mdd_bps,
                        win_rate_bps: r.win_rate_bps,
                        closed_trades: r.closed_trades,
                    })
            })
            .collect();
        Ok(GetLeadTrader {
            portfolio_id: p.id,
            nickname: p.nickname,
            bio: p.bio,
            avatar_file_id: p.avatar_file_id,
            profit_share_bps: p.profit_share_bps,
            max_copiers: p.max_copiers,
            min_copy_amount: p.min_copy_amount,
            status: p.status,
            created_at: p.created_at,
            trading_days: any.map_or(0, |r| r.trading_days),
            aum: any.map_or(0, |r| r.aum),
            copiers: any.map_or(0, |r| r.copiers),
            computed_at: any.map(|r| r.computed_at),
            stats,
            equity,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: getLeadTrader rules (CPY-4)"]
    fn get_lead_trader_rules() {}
}
