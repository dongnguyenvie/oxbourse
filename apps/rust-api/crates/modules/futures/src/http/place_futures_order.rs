//! `placeFuturesOrder`: `POST /v1/futures/orders`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::Deserialize;
use utoipa::ToSchema;

use super::schemas::{
    FuturesOrderBody, SideChoice, TifChoice, TypeChoice, answered_status, idempotency_key, invalid,
    member_id, positive, required_symbol,
};
use crate::app::{PlaceFuturesOrderInput, UseCases};
use crate::domain::{OrderRequest, OrderType};

// The body of `placeFuturesOrder` (FUT-3, FUT-4, FUT-11, FUT-12). Decimals are strings.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaceFuturesOrderInputBody {
    /// The perp market, e.g. `BTCUSDTPERP`
    #[schema(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
    #[schema(inline)]
    side: SideChoice,
    #[serde(rename = "type")]
    #[schema(inline)]
    order_type: TypeChoice,
    /// A limit order only; default `gtc`
    #[serde(default)]
    #[schema(inline, nullable = false)]
    time_in_force: Option<TifChoice>,
    /// Limit price, settle per contract; a limit order only
    #[serde(default)]
    #[schema(nullable = false)]
    price: Option<String>,
    /// Contracts (base units)
    quantity: String,
    /// Never increases the position (FUT-4); resized down to it (FUT-9)
    #[serde(default)]
    reduce_only: bool,
    /// The client's id of the order, unique among its open orders
    #[serde(default)]
    #[schema(nullable = false, pattern = r"^[A-Za-z0-9._:-]{1,36}$")]
    client_order_id: Option<String>,
}

#[utoipa::path(
    post,
    path = "/futures/orders",
    operation_id = "placeFuturesOrder",
    tag = "futures",
    summary = "Place a futures order; 202 when the engine has not answered within 1 s",
    security(("memberBearer" = [])),
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the order of the first request (XAP-2)")),
    request_body = PlaceFuturesOrderInputBody,
    responses(
        (status = 200, description = "The engine answered: the order as it stands (status rejected for an engine reject)", body = FuturesOrderBody),
        (status = 202, description = "Durable on the log, not answered yet: poll getFuturesOrder (XAP-5)", body = FuturesOrderBody)
    )
)]
pub(super) async fn place_futures_order(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    headers: HeaderMap,
    Json(body): Json<PlaceFuturesOrderInputBody>,
) -> HttpResult<(StatusCode, Json<FuturesOrderBody>)> {
    let key = idempotency_key(&headers)?;
    let symbol = required_symbol("body.symbol", body.symbol)?;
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
    let request = OrderRequest {
        side: body.side.into(),
        order_type: match body.order_type {
            TypeChoice::Limit => OrderType::Limit,
            TypeChoice::Market => OrderType::Market,
        },
        time_in_force: body.time_in_force.map(Into::into),
        price: body.price.map(|t| positive("body.price", &t)).transpose()?,
        quantity: positive("body.quantity", &body.quantity)?,
        reduce_only: body.reduce_only,
    };
    let out = cases
        .place_futures_order(PlaceFuturesOrderInput {
            member_id: member_id(&auth)?,
            symbol,
            request,
            client_order_id: body.client_order_id,
            idempotency_key: key,
        })
        .await?;
    Ok((answered_status(out.answered), Json(out.order.into())))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/futures/orders answers its contract and the problem codes"]
    fn place_futures_order_http() {}
}
