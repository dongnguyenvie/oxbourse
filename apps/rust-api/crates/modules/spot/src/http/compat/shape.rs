//! The JSON shapes of the compat answers (XAP-30): the order, the decimals with 8 places and the
//! millisecond times.

use std::str::FromStr;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde_json::{Value, json};

use crate::app::SpotOrder;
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
        OrderStatus::Pending | OrderStatus::New => "NEW",
        OrderStatus::PartiallyFilled => "PARTIALLY_FILLED",
        OrderStatus::Filled => "FILLED",
        OrderStatus::Canceled => "CANCELED",
        OrderStatus::Expired => "EXPIRED",
        OrderStatus::Rejected => "REJECTED",
    }
}

/// The compat order type (`LIMIT_MAKER` is a post-only limit).
pub fn order_type(o: &SpotOrder) -> &'static str {
    match (o.order_type.as_str(), o.time_in_force.as_deref()) {
        ("market", _) => "MARKET",
        (_, Some("post_only")) => "LIMIT_MAKER",
        _ => "LIMIT",
    }
}

/// The compat time in force (a market order and a post-only one say `GTC`).
pub fn tif(o: &SpotOrder) -> &'static str {
    match o.time_in_force.as_deref() {
        Some("ioc") => "IOC",
        Some("fok") => "FOK",
        _ => "GTC",
    }
}

/// The client order id, or the one made from the order id when the client sent none.
pub fn client_id(o: &SpotOrder) -> String {
    o.client_order_id
        .clone()
        .unwrap_or_else(|| format!("oxb{}", o.id))
}

/// An order in the query / open / cancel shape.
pub fn order(o: &SpotOrder) -> Value {
    json!({
        "symbol": o.symbol,
        "orderId": o.id,
        "orderListId": -1,
        "clientOrderId": client_id(o),
        "price": fixed(o.price.as_deref().unwrap_or("0")),
        "origQty": fixed(o.quantity.as_deref().unwrap_or("0")),
        "executedQty": fixed(&o.executed_quantity),
        "cummulativeQuoteQty": fixed(&o.cumulative_quote_quantity),
        "status": status(o.status),
        "timeInForce": tif(o),
        "type": order_type(o),
        "side": o.side.to_uppercase(),
        "stopPrice": "0.00000000",
        "icebergQty": "0.00000000",
        "time": ms(o.created_at),
        "updateTime": ms(o.updated_at),
        "isWorking": o.status.is_open(),
        "origQuoteOrderQty": fixed(o.quote_quantity.as_deref().unwrap_or("0")),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: compat shapes (XAP-30)"]
    fn shapes() {}
}
