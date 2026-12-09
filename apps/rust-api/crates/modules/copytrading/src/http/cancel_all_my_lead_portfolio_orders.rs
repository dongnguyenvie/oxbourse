//! `cancelAllMyLeadPortfolioOrders`: `DELETE /v1/copy/lead-portfolio/me/orders`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::lead_desk_schemas::{answered_status, symbol};
use super::schemas::member_id;
use crate::app::UseCases;

// The query of `cancelAllMyLeadPortfolioOrders`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CancelAllMyLeadPortfolioOrdersQuery {
    /// One market; absent: every market with open orders
    #[serde(default)]
    symbol: Option<String>,
}

// What `cancelAllMyLeadPortfolioOrders` canceled.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeadPortfolioOrdersCanceled)]
pub struct CanceledBody {
    /// The engine order ids, as digits
    canceled_order_ids: Vec<String>,
}

#[utoipa::path(
    delete,
    path = "/copy/lead-portfolio/me/orders",
    operation_id = "cancelAllMyLeadPortfolioOrders",
    tag = "copytrading",
    summary = "Cancel the open orders of my lead portfolio; 202 when the engine has not answered within 1 s",
    security(("memberBearer" = [])),
    params(CancelAllMyLeadPortfolioOrdersQuery),
    responses(
        (status = 200, description = "The orders canceled", body = CanceledBody),
        (status = 202, description = "The cancels are on the log, not answered yet (XAP-5)", body = CanceledBody)
    )
)]
pub(super) async fn cancel_all_my_lead_portfolio_orders(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<CancelAllMyLeadPortfolioOrdersQuery>,
) -> HttpResult<(StatusCode, Json<CanceledBody>)> {
    let symbol = q.symbol.map(|s| symbol("query.symbol", s)).transpose()?;
    let out = cases
        .cancel_all_my_lead_portfolio_orders(member_id(&auth)?, symbol)
        .await?;
    Ok((
        answered_status(out.answered),
        Json(CanceledBody {
            canceled_order_ids: out
                .canceled_order_ids
                .iter()
                .map(ToString::to_string)
                .collect(),
        }),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: DELETE /v1/copy/lead-portfolio/me/orders answers its contract and the problem codes"]
    fn cancel_all_my_lead_portfolio_orders_http() {}
}
