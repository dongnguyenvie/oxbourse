//! `closeMyLeadPortfolioPosition`: `POST /v1/copy/lead-portfolio/me/positions/{symbol}/close`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use oxb_kernel_http::{HttpResult, Json, OrderMemberAuth, Path};
use serde::Deserialize;
use utoipa::{IntoParams, ToSchema};

use super::lead_desk_schemas::{OrderBody, answered_status, idempotency_key, positive, symbol};
use super::schemas::member_id;
use crate::app::{CloseMyLeadPortfolioPositionInput, UseCases};

// The path of `closeMyLeadPortfolioPosition`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct CloseMyLeadPortfolioPositionPath {
    /// The perp market
    #[param(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
}

// The body of `closeMyLeadPortfolioPosition`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CloseMyLeadPortfolioPositionRequest {
    /// Contracts to close; absent closes the whole position
    #[serde(default)]
    #[schema(nullable = false)]
    quantity: Option<String>,
}

#[utoipa::path(
    post,
    path = "/copy/lead-portfolio/me/positions/{symbol}/close",
    operation_id = "closeMyLeadPortfolioPosition",
    tag = "copytrading",
    summary = "Close my lead portfolio's position on a symbol at market, whole or in part",
    security(("memberBearer" = [])),
    params(CloseMyLeadPortfolioPositionPath, ("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the order of the first request (XAP-2)")),
    request_body = CloseMyLeadPortfolioPositionRequest,
    responses(
        (status = 200, description = "The reduce-only market order as it stands", body = OrderBody),
        (status = 202, description = "Durable on the log, not answered yet (XAP-5)", body = OrderBody),
        oxb_kernel_http::openapi::RateLimited
    )
)]
pub(super) async fn close_my_lead_portfolio_position(
    State(cases): State<Arc<UseCases>>,
    OrderMemberAuth(auth): OrderMemberAuth,
    headers: HeaderMap,
    Path(path): Path<CloseMyLeadPortfolioPositionPath>,
    Json(body): Json<CloseMyLeadPortfolioPositionRequest>,
) -> HttpResult<(StatusCode, Json<OrderBody>)> {
    let key = idempotency_key(&headers)?;
    let out = cases
        .close_my_lead_portfolio_position(CloseMyLeadPortfolioPositionInput {
            member_id: member_id(&auth)?,
            symbol: symbol("path.symbol", path.symbol)?,
            quantity: body
                .quantity
                .map(|q| positive("body.quantity", &q))
                .transpose()?,
            idempotency_key: key,
        })
        .await?;
    Ok((answered_status(out.answered), Json(out.order.into())))
}

// Tested over HTTP in `crates/app/tests/copytrading_http.rs` (`lead_desk_operations`, OXB-9.11).
