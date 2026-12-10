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
    use chrono::TimeZone;

    use super::*;

    fn sample() -> SpotOrder {
        let at = Utc.timestamp_millis_opt(1_700_000_000_000).unwrap();
        SpotOrder {
            id: 42,
            symbol: "BTCUSDT".into(),
            client_order_id: None,
            side: "buy".into(),
            order_type: "limit".into(),
            time_in_force: Some("gtc".into()),
            price: Some("100.5".into()),
            quantity: Some("2".into()),
            quote_quantity: None,
            executed_quantity: "0.5".into(),
            cumulative_quote_quantity: "50.25".into(),
            status: OrderStatus::PartiallyFilled,
            reject_reason: None,
            created_at: at,
            updated_at: at,
        }
    }

    #[test]
    fn an_order_takes_the_widespread_shape() {
        // XAP-30
        assert_eq!(fixed("1.5"), "1.50000000");
        assert_eq!(fixed("0.123456789"), "0.12345679");
        assert_eq!(fixed("n/a"), "n/a");
        assert_eq!(fixed_dec(Decimal::from(3)), "3.00000000");
        let body = order(&sample());
        assert_eq!(
            body,
            json!({
                "symbol": "BTCUSDT",
                "orderId": 42,
                "orderListId": -1,
                "clientOrderId": "oxb42",
                "price": "100.50000000",
                "origQty": "2.00000000",
                "executedQty": "0.50000000",
                "cummulativeQuoteQty": "50.25000000",
                "status": "PARTIALLY_FILLED",
                "timeInForce": "GTC",
                "type": "LIMIT",
                "side": "BUY",
                "stopPrice": "0.00000000",
                "icebergQty": "0.00000000",
                "time": 1_700_000_000_000_i64,
                "updateTime": 1_700_000_000_000_i64,
                "isWorking": true,
                "origQuoteOrderQty": "0.00000000",
            })
        );
    }

    #[test]
    fn types_times_in_force_statuses_and_client_ids_map() {
        let with = |order_type_: &str, tif_: Option<&str>| SpotOrder {
            order_type: order_type_.into(),
            time_in_force: tif_.map(str::to_owned),
            ..sample()
        };
        for (kind, in_force, want_type, want_tif) in [
            ("market", None, "MARKET", "GTC"),
            ("limit", Some("post_only"), "LIMIT_MAKER", "GTC"),
            ("limit", Some("ioc"), "LIMIT", "IOC"),
            ("limit", Some("fok"), "LIMIT", "FOK"),
        ] {
            let o = with(kind, in_force);
            assert_eq!((order_type(&o), tif(&o)), (want_type, want_tif));
        }
        for (s, want) in [
            (OrderStatus::Pending, "NEW"),
            (OrderStatus::New, "NEW"),
            (OrderStatus::Filled, "FILLED"),
            (OrderStatus::Canceled, "CANCELED"),
            (OrderStatus::Expired, "EXPIRED"),
            (OrderStatus::Rejected, "REJECTED"),
        ] {
            assert_eq!(status(s), want);
        }
        let named = SpotOrder {
            client_order_id: Some("mine".into()),
            ..sample()
        };
        assert_eq!(client_id(&named), "mine");
    }
}
