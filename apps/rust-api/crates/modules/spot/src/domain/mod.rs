//! Entities and rules of the spot module (no IO): markets and their filters, orders and their
//! state (SPT-3, SPT-10..12).

pub mod engine;
pub mod market;
pub mod order;

pub use engine::{
    Answer, Asset, BPS_DENOM, EngineEvent, EngineOrder, Fill, MarketSpec, OrderKind, Outcome,
};
pub use market::{Market, MarketStatus, UnitError};
pub use order::{
    Checked, HoldAsset, OrderRequest, OrderStatus, OrderType, PlaceResult, Side, TimeInForce,
    place_result,
};

/// How long an order operation waits for the engine's answer before 202 (XAP-5).
pub const ANSWER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);

/// The ledger reference of an order's hold (SPT-11): the ledger-writer closes the hold it names.
pub fn hold_reference(order_id: u64) -> String {
    format!("spot:order:{order_id}")
}
