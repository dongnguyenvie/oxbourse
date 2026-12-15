//! `previewFuturesOrder`: `POST /v1/futures/orders/preview` (FUT-27, FUT-28).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{
    PositionSideChoice, SideChoice, TifChoice, TypeChoice, WorkingTypeChoice, invalid, member_id,
    positive, required_symbol,
};
use crate::app::{PreviewFuturesOrder, PreviewFuturesOrderInput, UseCases};
use crate::domain::OrderRequest;

// The body of `previewFuturesOrder` (FUT-27): the order draft, the leverage the submission would
// set, and exactly one of `quantity` and `quantityPercent`. Decimals are strings.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewFuturesOrderRequest {
    /// The perp market, e.g. `BTCUSDTPERP`
    #[schema(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
    #[schema(inline)]
    side: SideChoice,
    #[serde(rename = "type")]
    #[schema(inline)]
    order_type: TypeChoice,
    /// A `LIMIT` or `STOP_LIMIT` order only; default `gtc`
    #[serde(default)]
    #[schema(inline, nullable = false)]
    time_in_force: Option<TifChoice>,
    /// Limit price, settle per contract; a `LIMIT` or `STOP_LIMIT` order only
    #[serde(default)]
    #[schema(nullable = false)]
    price: Option<String>,
    /// Contracts (base units); exactly one of `quantity` and `quantityPercent`
    #[serde(default)]
    #[schema(nullable = false)]
    quantity: Option<String>,
    /// 0 to 100: an opening order budgets that share of the free collateral after the leverage
    /// change, a closing order takes that share of the reducible position (FUT-28)
    #[serde(default)]
    #[schema(nullable = false, minimum = 0, maximum = 100)]
    quantity_percent: Option<i64>,
    /// The leverage the submission sets before placing (RSK-10)
    #[schema(minimum = 1)]
    leverage: u32,
    /// The trigger price of a conditional order
    #[serde(default)]
    #[schema(nullable = false)]
    stop_price: Option<String>,
    /// The price a conditional order watches; default `MARK`
    #[serde(default)]
    #[schema(inline, nullable = false)]
    working_type: Option<WorkingTypeChoice>,
    /// A take-profit attached to the order (FUT-8)
    #[serde(default)]
    #[schema(nullable = false)]
    take_profit_price: Option<String>,
    /// A stop-loss attached to the order (FUT-8)
    #[serde(default)]
    #[schema(nullable = false)]
    stop_loss_price: Option<String>,
    /// Never increases the position (FUT-4)
    #[serde(default)]
    reduce_only: bool,
    /// As `placeFuturesOrder` (RSK-53)
    #[serde(default)]
    #[schema(inline, nullable = false)]
    position_side: Option<PositionSideChoice>,
}

// The quote of `previewFuturesOrder` (FUT-27): decimal strings in the settle asset (amounts) and
// base units (quantities). An estimate: it reserves nothing and promises no fill.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewFuturesOrderResponse {
    /// Whether the draft would pass admission now
    eligible: bool,
    /// A problem code (INSUFFICIENT_MARGIN, LEVERAGE_TOO_HIGH, REDUCE_ONLY_REJECTED, …) or
    /// `NO_AFFORDABLE_SIZE`; absent when eligible
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    refusal_code: Option<String>,
    /// The asked quantity; absent for a percentage
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    requested_quantity: Option<String>,
    /// The size after sizing and reduce-only resizing; `0` without an executable size
    admitted_quantity: String,
    opening_quantity: String,
    reducing_quantity: String,
    /// Initial margin of the opening lots only
    initial_margin: String,
    /// The taker fee reserve of the order (RSK-7), also on a close
    fee_reserve: String,
    /// The fee reserves of the attached TP/SL orders (FUT-8)
    attached_reserve: String,
    /// Margin added to the positions by the leverage change (RSK-10)
    leverage_top_up: String,
    /// Net change of the open orders' holds re-held at the new leverage, signed
    leverage_rehold: String,
    /// The order's own holds: initial margin, fee reserve and attached reserves
    total_required: String,
    /// Free collateral now (RSK-12)
    available_before: String,
    /// Free collateral after the leverage change, before the order's holds
    available_after: String,
    /// The price the hold uses: the order price or its slippage cap
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = false)]
    price: Option<String>,
    /// When it was calculated, ms since the epoch
    calculated_at_ms: i64,
}

impl From<PreviewFuturesOrder> for PreviewFuturesOrderResponse {
    fn from(p: PreviewFuturesOrder) -> Self {
        let t = |d: rust_decimal::Decimal| d.to_string();
        Self {
            eligible: p.eligible,
            refusal_code: p.refusal_code,
            requested_quantity: p.requested_quantity.map(|d| d.normalize().to_string()),
            admitted_quantity: t(p.admitted_quantity),
            opening_quantity: t(p.opening_quantity),
            reducing_quantity: t(p.reducing_quantity),
            initial_margin: t(p.initial_margin),
            fee_reserve: t(p.fee_reserve),
            attached_reserve: t(p.attached_reserve),
            leverage_top_up: t(p.leverage_top_up),
            leverage_rehold: t(p.leverage_rehold),
            total_required: t(p.total_required),
            available_before: t(p.available_before),
            available_after: t(p.available_after),
            price: p.price.map(|d| d.normalize().to_string()),
            calculated_at_ms: p.calculated_at.timestamp_millis(),
        }
    }
}

#[utoipa::path(
    post,
    path = "/futures/orders/preview",
    operation_id = "previewFuturesOrder",
    tag = "futures",
    summary = "Quote an order's holds and percentage size without placing anything (FUT-27); a refusal answers 200 with eligible false",
    security(("memberBearer" = [])),
    request_body = PreviewFuturesOrderRequest,
    responses(
        (status = 200, description = "The quote, or the refusal", body = PreviewFuturesOrderResponse),
        oxb_kernel_http::openapi::Unauthorized,
        (status = 404, description = "No such perp market: UNKNOWN_SYMBOL", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema),
        oxb_kernel_http::openapi::ValidationFailed,
        (status = 503, description = "The quote could not be calculated: ENGINE_UNAVAILABLE", content_type = "application/problem+json", body = oxb_kernel_http::openapi::ProblemSchema)
    )
)]
pub(super) async fn preview_futures_order(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Json(body): Json<PreviewFuturesOrderRequest>,
) -> HttpResult<Json<PreviewFuturesOrderResponse>> {
    let symbol = required_symbol("body.symbol", body.symbol)?;
    if body.quantity.is_some() == body.quantity_percent.is_some() {
        return Err(invalid("body", "exactly one of quantity and quantityPercent").into());
    }
    let quantity_percent = body
        .quantity_percent
        .map(|p| {
            u8::try_from(p)
                .ok()
                .filter(|p| *p <= 100)
                .ok_or_else(|| invalid("body.quantityPercent", "expected 0 to 100"))
        })
        .transpose()?;
    if body.leverage == 0 {
        return Err(invalid("body.leverage", "expected at least 1").into());
    }
    let request = OrderRequest {
        side: body.side.into(),
        order_type: body.order_type.into(),
        time_in_force: body.time_in_force.map(Into::into),
        price: body.price.map(|t| positive("body.price", &t)).transpose()?,
        quantity: body
            .quantity
            .map(|t| positive("body.quantity", &t))
            .transpose()?,
        reduce_only: body.reduce_only,
        stop_price: body
            .stop_price
            .map(|t| positive("body.stopPrice", &t))
            .transpose()?,
        working_type: body.working_type.map(Into::into),
        close_position: false,
        take_profit_price: body
            .take_profit_price
            .map(|t| positive("body.takeProfitPrice", &t))
            .transpose()?,
        stop_loss_price: body
            .stop_loss_price
            .map(|t| positive("body.stopLossPrice", &t))
            .transpose()?,
    };
    let out = cases
        .preview_futures_order(PreviewFuturesOrderInput {
            member_id: member_id(&auth)?,
            symbol,
            request,
            quantity_percent,
            leverage: body.leverage,
            position_side: body.position_side.map(Into::into),
        })
        .await?;
    Ok(Json(out.into()))
}

// Tested through the router in `crates/app/tests/` (OXB-16.5, ENG-444).
