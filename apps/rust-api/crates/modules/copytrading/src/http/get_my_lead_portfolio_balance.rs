//! `getMyLeadPortfolioBalance`: `GET /v1/copy/lead-portfolio/me/balance`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use super::schemas::member_id;
use crate::app::UseCases;

// The money of my lead portfolio's futures account (CPY-71, CPY-73). Amounts are minor units of
// USDT, integers in strings.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeadPortfolioBalance)]
pub struct BalanceBody {
    portfolio_id: Uuid,
    asset_id: Uuid,
    /// Free collateral
    available: String,
    /// Held by open orders and positions
    locked: String,
    /// Unrealized PnL of the open positions at the marks
    unrealized_pnl: String,
    /// available + locked + unrealizedPnl
    equity: String,
    /// What may be transferred out now (CPY-71)
    withdrawable: String,
    /// Copy wallets not closed on the portfolio
    open_copy_wallets: i64,
}

#[utoipa::path(
    get,
    path = "/copy/lead-portfolio/me/balance",
    operation_id = "getMyLeadPortfolioBalance",
    tag = "copytrading",
    summary = "My lead portfolio's futures balance and what may be withdrawn",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = BalanceBody))
)]
pub(super) async fn get_my_lead_portfolio_balance(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
) -> HttpResult<Json<BalanceBody>> {
    let b = cases
        .get_my_lead_portfolio_balance(member_id(&auth)?)
        .await?;
    Ok(Json(BalanceBody {
        portfolio_id: b.portfolio_id,
        asset_id: b.asset_id,
        available: b.available.to_string(),
        locked: b.locked.to_string(),
        unrealized_pnl: b.unrealized.to_string(),
        equity: b.equity.to_string(),
        withdrawable: b.withdrawable.to_string(),
        open_copy_wallets: b.open_copy_wallets,
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/copy/lead-portfolio/me/balance answers its contract and the problem codes"]
    fn get_my_lead_portfolio_balance_http() {}
}
