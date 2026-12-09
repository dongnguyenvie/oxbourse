//! Entities and rules of the futures module (no IO): perp markets and their filters, orders and
//! their state, isolated positions and the ledger flows of a fill (FUT-1..5, FUT-11..17).

pub mod engine;
pub mod market;
pub mod order;
pub mod position;

pub use engine::{
    Answer, BPS_DENOM, EngineEvent, EngineOrder, Fill, MarketSpec, OrderKind, Outcome,
};
pub use market::{Market, MarketStatus, UnitError};
pub use order::{
    Checked, OrderRequest, OrderStatus, OrderType, PlaceResult, Side, TimeInForce, place_result,
};
pub use position::{
    Admission, Figures, FillEffect, MarginOrder, PositionState, RiskSpec, Settlement,
    initial_margin, settle_fill,
};

/// How long an order operation waits for the engine's answer before 202 (XAP-5).
pub const ANSWER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);

/// Highest engine order id of a member order: liquidation orders use the ids at and above bit 63
/// (RSK-24), so the gateway's ids stay below it.
pub const MAX_ORDER_ID: u64 = (1 << 63) - 1;

/// The leverage of a member on a symbol before the member sets one (FUT-15): 10×, or the
/// market's max when lower.
pub const DEFAULT_LEVERAGE: u32 = 10;

/// The ledger reference of an order's hold (FUT-12).
pub fn hold_reference(order_id: u64) -> String {
    format!("futures:order:{order_id}")
}

/// The system ledger account of the realized `PnL` of `symbol` (FUT-13): the counterparty of every
/// member's realized profit and loss on the symbol.
pub fn pnl_account(symbol: &str) -> String {
    format!("pnl:{symbol}")
}

/// The system ledger account of the exchange's fees (SPT-27).
pub const FEES_ACCOUNT: &str = "fees";

/// The system ledger account of the insurance fund of a settle asset (RSK-21, RSK-31).
pub fn insurance_account(asset_code: &str) -> String {
    format!("insurance:{asset_code}")
}
