//! `cancelMyLeadPortfolioOrder`: `DELETE /v1/copy/lead-portfolios/me/orders/{orderId}`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use oxb_kernel_http::{HttpResult, Json, OrderMemberAuth, Path};
use serde::Deserialize;
use utoipa::IntoParams;

use super::lead_desk_schemas::{LeadPortfolioOrderResponse, answered_status};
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
    path = "/copy/lead-portfolios/me/orders/{orderId}",
    operation_id = "cancelMyLeadPortfolioOrder",
    tag = "copytrading",
    summary = "Cancel an open order of my lead portfolio; 202 when the engine has not answered within 1 s",
    security(("memberBearer" = [])),
    params(CancelMyLeadPortfolioOrderPath),
    responses(
        (status = 200, description = "The order as it stands", body = LeadPortfolioOrderResponse),
        (status = 202, description = "The cancel is on the log, not answered yet (XAP-5)", body = LeadPortfolioOrderResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "I have no lead portfolio: NOT_FOUND", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        (status = 409, description = "ORDER_NOT_OPEN (an unknown order id too)", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        oxb_kernel_http::openapi::RateLimited,
        (status = 503, description = "The engine's or the risk service's logs cannot be reached: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn cancel_my_lead_portfolio_order(
    State(cases): State<Arc<UseCases>>,
    OrderMemberAuth(auth): OrderMemberAuth,
    Path(path): Path<CancelMyLeadPortfolioOrderPath>,
) -> HttpResult<(StatusCode, Json<LeadPortfolioOrderResponse>)> {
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

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`lead_desk_operations`, OXB-9.11).
