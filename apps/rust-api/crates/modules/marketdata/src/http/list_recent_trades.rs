//! `listRecentTrades`: `GET /v1/recent-trades`.

use std::sync::Arc;

use axum::extract::State;
use oxb_engine_matching::{Side, Symbol};
use oxb_kernel_core::FieldError;
use oxb_kernel_http::{HttpResult, Json, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::app::Books;
use crate::domain::{errors, is_symbol};

// The query of `listRecentTrades`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListRecentTradesQuery {
    /// A spot or perp market, 1-32 of `A-Z0-9`, such as `BTCUSDT` or `BTCUSDTPERP`.
    symbol: String,
}

// One public fill in the shape of a `trades.<symbol>` frame (MKD-25): price in ticks and quantity
// in lots as decimal strings, `side` the taker's (`buy` or `sell`).
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RecentTrade {
    id: u64,
    price: String,
    qty: String,
    side: String,
}

// The response of `listRecentTrades`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = RecentTrades)]
pub struct ListRecentTradesResponse {
    symbol: String,
    /// At most 50, oldest first.
    trades: Vec<RecentTrade>,
}

#[utoipa::path(
    get,
    path = "/recent-trades",
    operation_id = "listRecentTrades",
    tag = "marketdata",
    summary = "The last 50 public trades of a spot or perp market",
    params(ListRecentTradesQuery),
    responses((status = 200, description = "OK", body = ListRecentTradesResponse), oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn list_recent_trades(
    State(books): State<Arc<Books>>,
    Query(q): Query<ListRecentTradesQuery>,
) -> HttpResult<Json<ListRecentTradesResponse>> {
    let symbol = Some(q.symbol.as_str())
        .filter(|s| is_symbol(s))
        .and_then(|s| Symbol::new(s).ok())
        .ok_or_else(|| {
            errors::invalid_query(vec![FieldError::new("query.symbol", "1-32 of A-Z0-9")])
        })?;
    let trades = books
        .recent_trades(&symbol)
        .into_iter()
        .map(|t| RecentTrade {
            id: t.id,
            price: t.price.to_string(),
            qty: t.size.to_string(),
            side: match t.taker_side {
                Side::Buy => "buy",
                Side::Sell => "sell",
            }
            .into(),
        })
        .collect();
    Ok(Json(ListRecentTradesResponse {
        symbol: q.symbol,
        trades,
    }))
}

// Tested through the router in `crates/app/tests/operations_http.rs` (OXB-15.50, ENG-444).
