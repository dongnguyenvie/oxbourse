//! `getLeadTrader`: `GET /v1/copy/lead-traders/{portfolioId}`.

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, NaiveDate, Utc};
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::schemas::{PortfolioStatus, member_id};
use crate::app::{GetLeadTrader, StatsLine, UseCases};

// The path of `getLeadTrader`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct GetLeadTraderPath {
    #[serde(rename = "portfolioId")]
    #[param(format = Uuid)]
    portfolio_id: Uuid,
}

// The stats of one period (CPY-4).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeadTraderStats)]
pub struct StatsLineBody {
    /// `7d`, `30d`, `90d` or `all`
    period: String,
    /// Return of the period in basis points
    roi_bps: i64,
    /// Net realized PnL of the period, minor units of USDT, an integer in a string
    pnl: String,
    /// Maximum drawdown of the period in basis points, 0 to 10000
    mdd_bps: i32,
    /// Winning closed trades over closed trades in basis points, 0 to 10000
    win_rate_bps: i32,
    closed_trades: String,
}

impl From<StatsLine> for StatsLineBody {
    fn from(s: StatsLine) -> Self {
        Self {
            period: s.period.as_str().to_owned(),
            roi_bps: s.roi_bps,
            pnl: s.pnl.to_string(),
            mdd_bps: s.mdd_bps,
            win_rate_bps: s.win_rate_bps,
            closed_trades: s.closed_trades.to_string(),
        }
    }
}

// One day of the equity chart.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeadTraderEquityPoint)]
pub struct EquityPointBody {
    /// UTC day, `YYYY-MM-DD`
    #[schema(value_type = String, format = Date)]
    day: NaiveDate,
    /// Minor units of USDT, an integer in a string
    equity: String,
}

// The public page of a lead trader (CPY-4).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeadTrader)]
pub struct LeadTraderBody {
    portfolio_id: Uuid,
    nickname: String,
    bio: String,
    #[schema(nullable = true)]
    avatar_file_id: Option<Uuid>,
    /// Profit share in basis points, 0 to 2000
    profit_share_bps: i32,
    max_copiers: i32,
    /// Minor units of USDT, an integer in a string
    min_copy_amount: String,
    status: PortfolioStatus,
    created_at: DateTime<Utc>,
    trading_days: i32,
    /// Copier equity, minor units of USDT, an integer in a string
    aum: String,
    copiers: i32,
    /// When the stats were computed; null before the first run
    #[schema(nullable = true)]
    computed_at: Option<DateTime<Utc>>,
    /// One entry per period once computed
    stats: Vec<StatsLineBody>,
    /// Daily equity of the last 90 days, oldest first
    equity: Vec<EquityPointBody>,
}

impl From<GetLeadTrader> for LeadTraderBody {
    fn from(t: GetLeadTrader) -> Self {
        Self {
            portfolio_id: t.portfolio_id,
            nickname: t.nickname,
            bio: t.bio,
            avatar_file_id: t.avatar_file_id,
            profit_share_bps: t.profit_share_bps,
            max_copiers: t.max_copiers,
            min_copy_amount: t.min_copy_amount.to_string(),
            status: if t.status == "suspended" {
                PortfolioStatus::Suspended
            } else {
                PortfolioStatus::Active
            },
            created_at: t.created_at,
            trading_days: t.trading_days,
            aum: t.aum.to_string(),
            copiers: t.copiers,
            computed_at: t.computed_at,
            stats: t.stats.into_iter().map(Into::into).collect(),
            equity: t
                .equity
                .into_iter()
                .map(|(day, equity)| EquityPointBody {
                    day,
                    equity: equity.to_string(),
                })
                .collect(),
        }
    }
}

// The answer of `getLeadTrader` (ENG-60, CPY-77).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeadTraderResponse {
    pub lead_trader: LeadTraderBody,
}

impl From<GetLeadTrader> for LeadTraderResponse {
    fn from(v: GetLeadTrader) -> Self {
        Self {
            lead_trader: v.into(),
        }
    }
}

#[utoipa::path(
    get,
    path = "/copy/lead-traders/{portfolioId}",
    operation_id = "getLeadTrader",
    tag = "copytrading",
    summary = "Public stats and profile of a lead trader",
    security(("memberBearer" = [])),
    params(GetLeadTraderPath),
    responses(
        (status = 200, description = "OK", body = LeadTraderResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "No such portfolio, or a private or hidden one of another member (CPY-43): NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed
    )
)]
pub(super) async fn get_lead_trader(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Path(p): Path<GetLeadTraderPath>,
) -> HttpResult<Json<LeadTraderResponse>> {
    let out = cases
        .get_lead_trader(member_id(&auth)?, p.portfolio_id)
        .await?;
    Ok(Json(out.into()))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`leaderboard_and_lead_trader_page`, OXB-9.11).
