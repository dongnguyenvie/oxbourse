//! `listLeaderboard` (CPY-40, CPY-42).

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::UseCases;
use crate::domain::stats::{MIN_TRADING_DAYS, Period};
use crate::infra::{self, LeaderboardRow, SortColumn};

/// The input of `listLeaderboard`.
#[derive(Debug, Clone)]
pub struct ListLeaderboardInput {
    pub period: Period,
    pub sort: SortColumn,
    pub page: PageInput,
}

/// One public portfolio on the leaderboard with its stats of the period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeaderboardEntry {
    pub portfolio_id: Uuid,
    pub nickname: String,
    pub avatar_file_id: Option<Uuid>,
    pub profit_share_bps: i32,
    pub roi_bps: i64,
    pub pnl: i64,
    pub mdd_bps: i32,
    pub win_rate_bps: i32,
    pub aum: i64,
    pub copiers: i32,
    pub trading_days: i32,
    pub computed_at: DateTime<Utc>,
    /// Keyset of the page: the value of the sort column.
    sort_value: i64,
}

impl From<LeaderboardRow> for LeaderboardEntry {
    fn from(r: LeaderboardRow) -> Self {
        Self {
            portfolio_id: r.portfolio_id,
            nickname: r.nickname,
            avatar_file_id: r.avatar_file_id,
            profit_share_bps: r.profit_share_bps,
            roi_bps: r.roi_bps,
            pnl: r.pnl,
            mdd_bps: r.mdd_bps,
            win_rate_bps: r.win_rate_bps,
            aum: r.aum,
            copiers: r.copiers,
            trading_days: r.trading_days,
            computed_at: r.computed_at,
            sort_value: r.sort_value,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Cursor {
    v: i64,
    id: Uuid,
}

impl UseCases {
    /// The leaderboard of public portfolios by one stat of one period (CPY-40): active, not
    /// hidden by staff, with at least 7 trading days; a lower drawdown ranks first, any other
    /// stat ranks higher first; ties break by portfolio id.
    ///
    /// # Errors
    /// 400 `INVALID_CURSOR`, a database error.
    pub async fn list_leaderboard(
        &self,
        input: ListLeaderboardInput,
    ) -> Result<Page<LeaderboardEntry>, AppError> {
        let after = input
            .page
            .after()
            .map(paging::decode::<Cursor>)
            .transpose()?
            .map(|c| (c.v, c.id));
        let limit = i64::try_from(input.page.fetch_limit()).unwrap_or(i64::MAX);
        let rows = infra::leaderboard(
            self.db.conn(),
            input.period.as_str(),
            input.sort,
            MIN_TRADING_DAYS,
            after,
            limit,
        )
        .await?;
        paging::build(
            rows.into_iter().map(LeaderboardEntry::from).collect(),
            &input.page,
            |e| Cursor {
                v: e.sort_value,
                id: e.portfolio_id,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: listLeaderboard rules (CPY-40)"]
    fn list_leaderboard_rules() {}
}
