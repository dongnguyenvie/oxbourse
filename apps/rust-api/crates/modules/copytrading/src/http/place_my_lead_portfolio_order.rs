//! `placeMyLeadPortfolioOrder`: `POST /v1/copy/lead-portfolio/me/orders`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::lead_desk_schemas::{
    OrderBody, SideChoice, TifChoice, TypeChoice, WorkingTypeChoice, answered_status,
    idempotency_key, positive, symbol,
};
use super::schemas::{invalid, member_id};
use crate::app::{DeskOrderRequest, PlaceMyLeadPortfolioOrderInput, UseCases};

// The body of `placeMyLeadPortfolioOrder`: the body of `placeFuturesOrder` (FUT-3, FUT-4, FUT-8,
// FUT-11, FUT-12, FUT-18). Decimals are strings.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaceMyLeadPortfolioOrderInputBody {
    /// The perp market, e.g. `BTCUSDTPERP`
    #[schema(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
    #[schema(inline)]
    side: SideChoice,
    #[serde(rename = "type")]
    #[schema(inline)]
    order_type: TypeChoice,
    /// A `LIMIT` or `STOP_LIMIT` order only; default `GTC`
    #[serde(default)]
    #[schema(inline, nullable = false)]
    time_in_force: Option<TifChoice>,
    /// Limit price; a `LIMIT` or `STOP_LIMIT` order only
    #[serde(default)]
    #[schema(nullable = false)]
    price: Option<String>,
    /// Contracts; absent for a `closePosition` order only
    #[serde(default)]
    #[schema(nullable = false)]
    quantity: Option<String>,
    /// The trigger price of a conditional order
    #[serde(default)]
    #[schema(nullable = false)]
    stop_price: Option<String>,
    /// The price a conditional order watches; default `MARK`
    #[serde(default)]
    #[schema(inline, nullable = false)]
    working_type: Option<WorkingTypeChoice>,
    /// Closes the whole position at trigger (FUT-8)
    #[serde(default)]
    close_position: bool,
    /// A take-profit attached to this order (FUT-8)
    #[serde(default)]
    #[schema(nullable = false)]
    take_profit_price: Option<String>,
    /// A stop-loss attached to this order (FUT-8)
    #[serde(default)]
    #[schema(nullable = false)]
    stop_loss_price: Option<String>,
    /// Never increases the position (FUT-4)
    #[serde(default)]
    reduce_only: bool,
    /// The client's id of the order, unique among its open orders
    #[serde(default)]
    #[schema(nullable = false, pattern = r"^[A-Za-z0-9._:-]{1,36}$")]
    client_order_id: Option<String>,
}

fn decimal(
    location: &str,
    raw: Option<String>,
) -> Result<Option<rust_decimal::Decimal>, oxb_kernel_core::AppError> {
    raw.map(|t| positive(location, &t)).transpose()
}

#[utoipa::path(
    post,
    path = "/copy/lead-portfolio/me/orders",
    operation_id = "placeMyLeadPortfolioOrder",
    tag = "copytrading",
    summary = "Place an order on my lead portfolio's futures account; its fills are mirrored to copiers. 202 when the engine has not answered within 1 s",
    security(("memberBearer" = [])),
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the order of the first request (XAP-2)")),
    request_body = PlaceMyLeadPortfolioOrderInputBody,
    responses(
        (status = 200, description = "The engine answered: the order as it stands", body = OrderBody),
        (status = 202, description = "Durable on the log, not answered yet: poll listMyLeadPortfolioOpenOrders (XAP-5)", body = OrderBody)
    )
)]
pub(super) async fn place_my_lead_portfolio_order(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    headers: HeaderMap,
    Json(body): Json<PlaceMyLeadPortfolioOrderInputBody>,
) -> HttpResult<(StatusCode, Json<OrderBody>)> {
    let key = idempotency_key(&headers)?;
    let symbol = symbol("body.symbol", body.symbol)?;
    if let Some(id) = &body.client_order_id {
        let ok = (1..=36).contains(&id.len())
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'));
        if !ok {
            return Err(invalid(
                "body.clientOrderId",
                "expected 1 to 36 of A-Z a-z 0-9 . _ : -",
            )
            .into());
        }
    }
    let request = DeskOrderRequest {
        symbol,
        side: body.side.into(),
        order_type: body.order_type.as_str().to_owned(),
        time_in_force: body.time_in_force.map(|t| t.as_str().to_owned()),
        price: decimal("body.price", body.price)?,
        quantity: decimal("body.quantity", body.quantity)?,
        stop_price: decimal("body.stopPrice", body.stop_price)?,
        working_type: body.working_type.map(|w| w.as_str().to_owned()),
        close_position: body.close_position,
        take_profit_price: decimal("body.takeProfitPrice", body.take_profit_price)?,
        stop_loss_price: decimal("body.stopLossPrice", body.stop_loss_price)?,
        reduce_only: body.reduce_only,
        client_order_id: body.client_order_id,
    };
    let out = cases
        .place_my_lead_portfolio_order(PlaceMyLeadPortfolioOrderInput {
            member_id: member_id(&auth)?,
            request,
            idempotency_key: key,
        })
        .await?;
    Ok((answered_status(out.answered), Json(out.order.into())))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/copy/lead-portfolio/me/orders answers its contract and the problem codes"]
    fn place_my_lead_portfolio_order_http() {}
}
