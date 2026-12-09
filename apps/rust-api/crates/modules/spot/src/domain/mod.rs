//! Entities and rules of the spot module (no IO): markets and their filters, orders and their
//! state (SPT-3, SPT-10..12).

pub mod engine;
pub mod jobs;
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

/// How old a `pending` order is before the sweep may resolve it (SPT-14): longer than any append
/// of its place command can take (the JetStream ack wait included), so no append of it is still
/// in flight.
pub const PENDING_STALE: std::time::Duration = std::time::Duration::from_secs(60);

/// The stored reason of an order whose place command reached no book (SPT-12, SPT-14).
pub const ENGINE_UNAVAILABLE: &str = "engine_unavailable";

/// The ledger reference of an order's hold (SPT-11): the ledger-writer closes the hold it names.
/// The one definition: the gateway, the projector and the ledger-writer adapter all use it.
pub fn hold_reference(order_id: u64) -> String {
    format!("spot:order:{order_id}")
}

/// The idempotency key of the release of an order's hold by the gateway, the projector or the
/// sweep (SPT-11, SPT-14): one release per order, whoever gets there first.
pub fn release_key(order_id: u64) -> String {
    format!("{}:release", hold_reference(order_id))
}

/// The stored reject reason of an outcome that reached no book (SPT-12): `None` for one that
/// did (`Events`) or concerns no order (`Open`).
pub fn bookless_reason(outcome: &Outcome) -> Option<&'static str> {
    match outcome {
        Outcome::UnknownSymbol => Some("unknown_symbol"),
        Outcome::Malformed => Some("malformed"),
        Outcome::Events(_) | Outcome::Open => None,
    }
}
