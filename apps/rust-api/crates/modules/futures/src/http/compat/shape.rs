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
    use chrono::TimeZone;
    use uuid::Uuid;

    use super::*;
    use crate::domain::PositionSide;

    fn sample() -> FuturesOrder {
        let at = Utc.timestamp_millis_opt(1_700_000_000_000).unwrap();
        FuturesOrder {
            id: 42,
            member_id: Uuid::nil(),
            symbol: "BTCUSDTPERP".into(),
            client_order_id: None,
            side: "sell".into(),
            order_type: "limit".into(),
            time_in_force: Some("gtc".into()),
            price: Some("100.5".into()),
            quantity: "2".into(),
            reduce_only: true,
            leverage: 10,
            executed_quantity: "0.5".into(),
            cumulative_quote_quantity: "50.25".into(),
            status: OrderStatus::PartiallyFilled,
            reject_reason: None,
            stop_price: None,
            working_type: None,
            close_position: false,
            parent_order_id: None,
            created_at: at,
            updated_at: at,
            position_side: PositionSide::Both,
        }
    }

    #[test]
    fn an_order_takes_the_widespread_shape() {
        // XAP-30, XAP-36
        assert_eq!(
            order(&sample()),
            json!({
                "symbol": "BTCUSDTPERP",
                "orderId": 42,
                "clientOrderId": "oxb42",
                "price": "100.50000000",
                "avgPrice": "100.50000000",
                "origQty": "2.00000000",
                "executedQty": "0.50000000",
                "cumQuote": "50.25000000",
                "status": "PARTIALLY_FILLED",
                "timeInForce": "GTC",
                "type": "LIMIT",
                "origType": "LIMIT",
                "side": "SELL",
                "positionSide": "BOTH",
                "reduceOnly": true,
                "closePosition": false,
                "stopPrice": "0.00000000",
                "workingType": "CONTRACT_PRICE",
                "priceProtect": false,
                "time": 1_700_000_000_000_i64,
                "updateTime": 1_700_000_000_000_i64,
            })
        );
        let unfilled = FuturesOrder {
            executed_quantity: "0".into(),
            ..sample()
        };
        assert_eq!(avg_price(&unfilled), Decimal::ZERO);
    }

    #[test]
    fn types_times_in_force_statuses_and_triggers_map() {
        // XAP-37
        for (kind, want) in [
            ("market", "MARKET"),
            ("limit", "LIMIT"),
            ("stop_market", "STOP_MARKET"),
            ("stop_loss", "STOP_MARKET"),
            ("stop_limit", "STOP"),
            ("take_profit", "TAKE_PROFIT_MARKET"),
        ] {
            let o = FuturesOrder {
                order_type: kind.into(),
                ..sample()
            };
            assert_eq!(order_type(&o), want, "{kind}");
        }
        for (in_force, want) in [
            (Some("ioc"), "IOC"),
            (Some("fok"), "FOK"),
            (Some("post_only"), "GTX"),
            (None, "GTC"),
        ] {
            let o = FuturesOrder {
                time_in_force: in_force.map(str::to_owned),
                ..sample()
            };
            assert_eq!(tif(&o), want);
        }
        assert_eq!(status(OrderStatus::Untriggered), "NEW");
        assert_eq!(status(OrderStatus::Canceled), "CANCELED");
        let conditional = FuturesOrder {
            stop_price: Some("99".into()),
            working_type: Some("mark".into()),
            client_order_id: Some("mine".into()),
            ..sample()
        };
        assert_eq!(stop_price(&conditional), "99.00000000");
        assert_eq!(working_type(&conditional), "MARK_PRICE");
        assert_eq!(client_id(&conditional), "mine");
    }
}
