//! The JSON shapes of the compat answers (XAP-30, XAP-36): the order, the decimals with 8 places
//! and the millisecond times.

use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde_json::{Value, json};

use crate::app::FuturesOrder;
use crate::domain::OrderStatus;

/// A decimal text with 8 places, the way the widespread layout prints amounts.
pub fn fixed(text: &str) -> String {
    Decimal::from_str(text).map_or_else(|_| text.to_owned(), |d| format!("{:.8}", d.round_dp(8)))
}

/// A decimal with 8 places.
pub fn fixed_dec(d: Decimal) -> String {
    format!("{:.8}", d.round_dp(8))
}

/// Milliseconds since the epoch.
pub fn ms(t: DateTime<Utc>) -> i64 {
    t.timestamp_millis()
}

/// The compat status of an order.
pub fn status(s: OrderStatus) -> &'static str {
    match s {
        OrderStatus::Untriggered | OrderStatus::Pending | OrderStatus::New => "NEW",
        OrderStatus::PartiallyFilled => "PARTIALLY_FILLED",
        OrderStatus::Filled => "FILLED",
        OrderStatus::Canceled => "CANCELED",
        OrderStatus::Expired => "EXPIRED",
        OrderStatus::Rejected => "REJECTED",
    }
}

/// The compat order type (XAP-37): a stop-limit is `STOP`, a stop-loss `STOP_MARKET`, a
/// take-profit `TAKE_PROFIT_MARKET`.
pub fn order_type(o: &FuturesOrder) -> &'static str {
    match o.order_type.as_str() {
        "market" => "MARKET",
        "stop_market" | "stop_loss" => "STOP_MARKET",
        "stop_limit" => "STOP",
        "take_profit" => "TAKE_PROFIT_MARKET",
        _ => "LIMIT",
    }
}

/// The compat working type: `MARK_PRICE` or `CONTRACT_PRICE` (the last price, also for an order
/// that watches nothing).
pub fn working_type(o: &FuturesOrder) -> &'static str {
    if o.working_type.as_deref() == Some("mark") {
        "MARK_PRICE"
    } else {
        "CONTRACT_PRICE"
    }
}

/// The compat stop price: 0 for an order that has none.
pub fn stop_price(o: &FuturesOrder) -> String {
    fixed(o.stop_price.as_deref().unwrap_or("0"))
}

/// The compat time in force (`GTX` is post-only; a market order says `GTC`).
pub fn tif(o: &FuturesOrder) -> &'static str {
    match o.time_in_force.as_deref() {
        Some("ioc") => "IOC",
        Some("fok") => "FOK",
        Some("post_only") => "GTX",
        _ => "GTC",
    }
}

/// The client order id, or the one made from the order id when the client sent none.
pub fn client_id(o: &FuturesOrder) -> String {
    o.client_order_id
        .clone()
        .unwrap_or_else(|| format!("oxb{}", o.id))
}

/// The average fill price: the settle notional over the executed quantity.
pub fn avg_price(o: &FuturesOrder) -> Decimal {
    let dec = |t: &str| Decimal::from_str(t).unwrap_or_default();
    let qty = dec(&o.executed_quantity);
    if qty > Decimal::ZERO {
        dec(&o.cumulative_quote_quantity) / qty
    } else {
        Decimal::ZERO
    }
}

/// An order in the new / query / cancel / open shape.
pub fn order(o: &FuturesOrder) -> Value {
    json!({
        "symbol": o.symbol,
        "orderId": o.id,
        "clientOrderId": client_id(o),
        "price": fixed(o.price.as_deref().unwrap_or("0")),
        "avgPrice": fixed_dec(avg_price(o)),
        "origQty": fixed(&o.quantity),
        "executedQty": fixed(&o.executed_quantity),
        "cumQuote": fixed(&o.cumulative_quote_quantity),
        "status": status(o.status),
        "timeInForce": tif(o),
        "type": order_type(o),
        "origType": order_type(o),
        "side": o.side.to_uppercase(),
        "positionSide": o.position_side.as_compat(),
        "reduceOnly": o.reduce_only,
        "closePosition": o.close_position,
        "stopPrice": stop_price(o),
        "workingType": working_type(o),
        "priceProtect": false,
        "time": ms(o.created_at),
        "updateTime": ms(o.updated_at),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: compat shapes (XAP-30)"]
    fn shapes() {}
}
