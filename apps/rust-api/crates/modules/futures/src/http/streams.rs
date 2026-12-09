//! The contract of the private stream frames (XAP-20, FUT-17) for the realtime catalog of
//! `GET /v1/realtime`: the same fields as the frames `crate::app::streams` sends.

use chrono::{DateTime, Utc};
use oxb_mod_realtime_port::Event;
use serde::Serialize;
use utoipa::ToSchema;

use crate::app::streams::{ORDERS, POSITIONS, TRADES};

// An order change on the private `orders` stream (FUT-17). Decimals are strings.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = FuturesOrderUpdate)]
pub struct OrderUpdate {
    /// The member's private message sequence (XAP-21)
    pub seq: i64,
    /// `futures`
    pub product: &'static str,
    /// The engine order id, as digits
    pub order_id: String,
    pub symbol: String,
    #[schema(required = true)]
    pub client_order_id: Option<String>,
    /// `buy` or `sell`
    pub side: String,
    /// `limit`, `market`, `stop_market`, `stop_limit`, `take_profit` or `stop_loss`
    #[serde(rename = "type")]
    pub order_type: String,
    #[schema(required = true)]
    pub price: Option<String>,
    pub quantity: String,
    pub reduce_only: bool,
    pub executed_quantity: String,
    /// `untriggered`, `pending`, `new`, `partially_filled`, `filled`, `canceled`, `expired` or
    /// `rejected`
    pub status: String,
    #[schema(required = true)]
    pub reject_reason: Option<String>,
    /// The trigger price of a conditional order (FUT-18)
    #[schema(required = true)]
    pub stop_price: Option<String>,
    /// `mark` or `last`, a conditional order only
    #[schema(required = true)]
    pub working_type: Option<String>,
    pub close_position: bool,
    /// The order a TP/SL is attached to, as digits (FUT-8)
    #[schema(required = true)]
    pub parent_order_id: Option<String>,
    pub updated_at: DateTime<Utc>,
}

// A fill of the member on the private `trades` stream (FUT-17).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = FuturesTradeUpdate)]
pub struct TradeUpdate {
    /// The member's private message sequence (XAP-21)
    pub seq: i64,
    /// `futures`
    pub product: &'static str,
    /// The trade id, as digits
    pub trade_id: String,
    pub symbol: String,
    /// The member's order, as digits
    pub order_id: String,
    pub side: String,
    pub is_maker: bool,
    pub price: String,
    pub quantity: String,
    /// The member's fee, settle asset
    pub fee: String,
    /// The realized `PnL` of the fill, settle asset
    pub realized_pnl: String,
}

// A position change on the private `positions` stream (FUT-17).
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
#[schema(as = FuturesPositionUpdate)]
pub struct PositionUpdate {
    /// The member's private message sequence (XAP-21)
    pub seq: i64,
    pub symbol: String,
    /// `long`, `short` or `flat`
    pub direction: String,
    pub quantity: String,
    #[schema(required = true)]
    pub entry_price: Option<String>,
    pub margin: String,
    pub leverage: u32,
    pub realized_pnl: String,
    pub updated_at: DateTime<Utc>,
    /// `both` (one-way), `long` or `short` (hedge mode, RSK-53)
    pub position_side: String,
}

/// The realtime events of the module, for the catalog of `GET /v1/realtime`.
pub fn events() -> Vec<Event> {
    vec![
        Event::payload::<OrderUpdate>(
            ORDERS,
            "FuturesOrderUpdateEvent",
            "A futures order of the member changed (FUT-17)",
        ),
        Event::payload::<TradeUpdate>(
            TRADES,
            "FuturesTradeUpdateEvent",
            "A futures fill of the member (FUT-17)",
        ),
        Event::payload::<PositionUpdate>(
            POSITIONS,
            "FuturesPositionUpdateEvent",
            "A futures position of the member changed (FUT-17)",
        ),
    ]
}
