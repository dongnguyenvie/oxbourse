//! The canonical original request of a gateway order (XAP-40, XAP-2): what the caller asked, with
//! normalized decimals and filled-in defaults, stored with the order before admission clips its
//! size, so a repeated idempotency key is compared with the original and not with the mutable
//! order row.

use oxb_kernel_db::{Conn, DbError};
use rust_decimal::Decimal;
use serde_json::{Value, json};

use crate::domain::{OrderRequest, OrderType, PositionSide, TimeInForce, WorkingType};

/// The version of the canonical form; bump it when a field is added.
pub const VERSION: u32 = 1;

fn text(d: Option<Decimal>) -> Value {
    d.map_or(Value::Null, |d| Value::String(d.normalize().to_string()))
}

/// The canonical form of a request. `asked_reduce_only` is the caller's own `reduceOnly` (hedge
/// admission derives it for a closing side). Holds no header, signature or credential.
#[must_use]
pub fn canonical(
    symbol: &str,
    request: &OrderRequest,
    asked_reduce_only: bool,
    side: PositionSide,
    client_order_id: Option<&str>,
) -> Value {
    let tif = match request.order_type {
        OrderType::Limit | OrderType::StopLimit => {
            Some(request.time_in_force.unwrap_or(TimeInForce::Gtc).as_str())
        }
        _ => None,
    };
    json!({
        "v": VERSION,
        "symbol": symbol,
        "side": request.side.as_str(),
        "positionSide": side.as_str(),
        "type": request.order_type.as_str(),
        "timeInForce": tif,
        // a closePosition order has no asked size
        "quantity": if request.close_position { Value::Null } else { text(request.quantity) },
        "price": text(request.price),
        "stopPrice": text(request.stop_price),
        "workingType": request.watching().map(WorkingType::as_str),
        "reduceOnly": asked_reduce_only,
        "closePosition": request.close_position,
        "takeProfitPrice": text(request.take_profit_price),
        "stopLossPrice": text(request.stop_loss_price),
        "clientOrderId": client_order_id,
    })
}

/// The stored canonical request of order `id`; `None` for a legacy order or a missing one.
///
/// # Errors
/// A database error.
pub async fn stored(conn: Conn<'_>, id: i64) -> Result<Option<Value>, DbError> {
    let mut guard = conn.acquire().await?;
    let row: Option<Option<Value>> =
        sqlx::query_scalar("SELECT original_request FROM futures_orders WHERE id = $1")
            .bind(id)
            .fetch_optional(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?;
    Ok(row.flatten())
}
