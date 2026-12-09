//! What the order operations return: an order (SPT-12) and a fill of the member (SPT-8).

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::domain::{Market, OrderStatus, PlaceResult};
use crate::infra::{OrderRow, TradeRow};

/// A member order and its state.
#[derive(Debug, Clone, PartialEq)]
pub struct SpotOrder {
    pub id: i64,
    pub symbol: String,
    pub client_order_id: Option<String>,
    pub side: String,
    pub order_type: String,
    pub time_in_force: Option<String>,
    pub price: Option<String>,
    pub quantity: Option<String>,
    pub quote_quantity: Option<String>,
    pub executed_quantity: String,
    pub cumulative_quote_quantity: String,
    pub status: OrderStatus,
    pub reject_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Trims the trailing zeros of a stored decimal (`1.500000000000000000` → `1.5`).
pub(crate) fn trim(d: String) -> String {
    if !d.contains('.') {
        return d;
    }
    let t = d.trim_end_matches('0').trim_end_matches('.');
    t.to_owned()
}

impl From<OrderRow> for SpotOrder {
    fn from(r: OrderRow) -> Self {
        Self {
            id: r.id,
            symbol: r.symbol,
            client_order_id: r.client_order_id,
            side: r.side,
            order_type: r.order_type,
            time_in_force: r.time_in_force,
            price: r.price.map(trim),
            quantity: r.quantity.map(trim),
            quote_quantity: r.quote_quantity.map(trim),
            executed_quantity: trim(r.executed_quantity),
            cumulative_quote_quantity: trim(r.cumulative_quote_quantity),
            status: OrderStatus::parse(&r.status),
            reject_reason: r.reject_reason,
            created_at: r.created_at,
            updated_at: r.updated_at,
        }
    }
}

impl SpotOrder {
    /// The order as the engine's answer left it (XAP-5), before the projection catches up.
    pub(crate) fn answered(mut self, market: &Market, r: &PlaceResult, at: DateTime<Utc>) -> Self {
        self.status = r.status;
        if let Some(reason) = r.reject_reason {
            self.reject_reason = Some(reason.to_owned());
        }
        self.executed_quantity = market.quantity(r.filled).to_string();
        self.cumulative_quote_quantity = Market::units(r.quote, market.quote_scale).to_string();
        self.updated_at = at;
        self
    }
}

/// One fill of the member, from its side.
#[derive(Debug, Clone, PartialEq)]
pub struct SpotTrade {
    pub id: i64,
    pub symbol: String,
    pub order_id: i64,
    pub side: String,
    pub is_maker: bool,
    pub price: String,
    pub quantity: String,
    pub quote_quantity: String,
    pub fee: String,
    pub fee_asset_id: Uuid,
    pub created_at: DateTime<Utc>,
}

impl From<TradeRow> for SpotTrade {
    fn from(r: TradeRow) -> Self {
        Self {
            id: r.id,
            symbol: r.symbol,
            order_id: r.order_id,
            side: r.side,
            is_maker: r.is_maker,
            price: trim(r.price),
            quantity: trim(r.quantity),
            quote_quantity: trim(r.quote_quantity),
            fee: trim(r.fee),
            fee_asset_id: r.fee_asset_id,
            created_at: r.created_at,
        }
    }
}
