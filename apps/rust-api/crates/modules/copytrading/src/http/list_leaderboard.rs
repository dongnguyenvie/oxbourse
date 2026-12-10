//! `listLeaderboard`: `GET /v1/copy/leaderboard`.

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::PageInput;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::schemas::invalid;
use crate::app::{LeaderboardEntry, ListLeaderboardInput, UseCases};
use crate::domain::stats::{Period, SortColumn};

const FIRST_MAX: i64 = 100;

// The query of `listLeaderboard`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListLeaderboardQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// `7d`, `30d`, `90d` or `all` (default `30d`)
    #[serde(default)]
    period: Option<String>,
    /// `roi`, `pnl`, `mdd`, `winRate`, `aum` or `copiers` (default `roi`); `mdd` ranks lowest first
    #[serde(default)]
    sort: Option<String>,
}

fn default_first() -> i64 {
    20
}

// One public portfolio on the leaderboard (CPY-40).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeaderboardEntry)]
pub struct LeaderboardEntryBody {
    portfolio_id: Uuid,
    nickname: String,
    #[schema(nullable = true)]
    avatar_file_id: Option<Uuid>,
    /// Profit share in basis points, 0 to 2000
    profit_share_bps: i32,
    /// Return of the period in basis points
    roi_bps: i64,
    /// Net realized PnL of the period, minor units of USDT, an integer in a string
    pnl: String,
    /// Maximum drawdown of the period in basis points, 0 to 10000
    mdd_bps: i32,
    /// Winning closed trades over closed trades in basis points, 0 to 10000
    win_rate_bps: i32,
    /// Copier equity, minor units of USDT, an integer in a string
    aum: String,
    copiers: i32,
    trading_days: i32,
    computed_at: DateTime<Utc>,
}

impl From<LeaderboardEntry> for LeaderboardEntryBody {
    fn from(e: LeaderboardEntry) -> Self {
        Self {
            portfolio_id: e.portfolio_id,
            nickname: e.nickname,
            avatar_file_id: e.avatar_file_id,
            profit_share_bps: e.profit_share_bps,
            roi_bps: e.roi_bps,
            pnl: e.pnl.to_string(),
            mdd_bps: e.mdd_bps,
            win_rate_bps: e.win_rate_bps,
            aum: e.aum.to_string(),
            copiers: e.copiers,
            trading_days: e.trading_days,
            computed_at: e.computed_at,
        }
    }
}

// The response of `listLeaderboard`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageLeaderboardEntry)]
pub struct PageLeaderboardEntryBody {
    #[schema(nullable = true)]
    data: Vec<LeaderboardEntryBody>,
    page_info: PageInfoBody,
}

fn sort_of(s: Option<&str>) -> Option<SortColumn> {
    match s.unwrap_or("roi") {
        "roi" => Some(SortColumn::Roi),
        "pnl" => Some(SortColumn::Pnl),
        "mdd" => Some(SortColumn::Mdd),
        "winRate" => Some(SortColumn::WinRate),
        "aum" => Some(SortColumn::Aum),
        "copiers" => Some(SortColumn::Copiers),
        _ => None,
    }
}

#[utoipa::path(
    get,
    path = "/copy/leaderboard",
    operation_id = "listLeaderboard",
    tag = "copytrading",
    summary = "Leaderboard of public lead portfolios",
    security(("memberBearer" = [])),
    params(ListLeaderboardQuery),
    responses(
        (status = 200, description = "OK", body = PageLeaderboardEntryBody),
        (status = 400, description = "The cursor is malformed: INVALID_CURSOR", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::Unauthorized,
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn list_leaderboard(
    State(cases): State<Arc<UseCases>>,
    _auth: MemberAuth,
    Query(q): Query<ListLeaderboardQuery>,
) -> HttpResult<Json<PageLeaderboardEntryBody>> {
    if !(1..=FIRST_MAX).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let period = Period::parse(q.period.as_deref().unwrap_or("30d"))
        .ok_or_else(|| invalid("query.period", "expected 7d, 30d, 90d or all"))?;
    let sort = sort_of(q.sort.as_deref()).ok_or_else(|| {
        invalid(
            "query.sort",
            "expected roi, pnl, mdd, winRate, aum or copiers",
        )
    })?;
    let page = cases
        .list_leaderboard(ListLeaderboardInput {
            period,
            sort,
            page: PageInput {
                first: q.first,
                after: q.after,
            },
        })
        .await?;
    Ok(Json(PageLeaderboardEntryBody {
        data: page.data.into_iter().map(Into::into).collect(),
        page_info: page.page_info.into(),
    }))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`leaderboard_and_lead_trader_page`, OXB-9.11).
