//! `cancelMyLeadPortfolioOrder`: `DELETE /v1/copy/lead-portfolio/me/orders/{orderId}`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use super::lead_desk_schemas::{OrderBody, answered_status};
use super::schemas::{invalid, member_id};
use crate::app::UseCases;

// The path of `cancelMyLeadPortfolioOrder`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct CancelMyLeadPortfolioOrderPath {
    /// The engine order id, as digits
    #[serde(rename = "orderId")]
    #[param(pattern = "^[0-9]{1,19}$")]
    order_id: String,
}

#[utoipa::path(
    delete,
    path = "/copy/lead-portfolio/me/orders/{orderId}",
    operation_id = "cancelMyLeadPortfolioOrder",
    tag = "copytrading",
    summary = "Cancel an open order of my lead portfolio; 202 when the engine has not answered within 1 s",
    security(("memberBearer" = [])),
    params(CancelMyLeadPortfolioOrderPath),
    responses(
        (status = 200, description = "The order as it stands", body = OrderBody),
        (status = 202, description = "The cancel is on the log, not answered yet (XAP-5)", body = OrderBody)
    )
)]
pub(super) async fn cancel_my_lead_portfolio_order(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Path(path): Path<CancelMyLeadPortfolioOrderPath>,
) -> HttpResult<(StatusCode, Json<OrderBody>)> {
    let order_id = path
        .order_id
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(|| invalid("path.orderId", "expected an order id"))?;
    let out = cases
        .cancel_my_lead_portfolio_order(member_id(&auth)?, order_id)
        .await?;
    Ok((answered_status(out.answered), Json(out.order.into())))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: DELETE /v1/copy/lead-portfolio/me/orders/{orderId} answers its contract and the problem codes"]
    fn cancel_my_lead_portfolio_order_http() {}
}
