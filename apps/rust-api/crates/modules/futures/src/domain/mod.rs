//! Entities and rules of the futures module (no IO): perp markets and their filters, orders and
//! their state, isolated positions and the ledger flows of a fill (FUT-1..5, FUT-11..17).

pub mod adl;
pub mod cross;
pub mod engine;
pub mod errors;
pub mod hedge;
pub mod jobs;
pub mod market;
pub mod order;
pub mod position;
pub mod risk_loop;
pub mod trigger;

pub use adl::{AdlApplied, AdlExecution, AdlLeg};
pub use cross::{MarginType, WalletCover, cross_funding_effect, wallet_cover};
pub use engine::{
    Answer, BPS_DENOM, EngineEvent, EngineOrder, Fill, MarketSpec, OrderKind, Outcome,
};
pub use hedge::{PositionSide, hedge_split, order_side_for_mode};
pub use market::{Market, MarketBracket, MarketStatus, Tier, UnitError};
pub use order::{
    Checked, OrderRequest, OrderStatus, OrderType, PlaceResult, Side, TimeInForce, WorkingType,
    place_result,
};
pub use position::{
    Admission, Figures, FillEffect, MarginOrder, PositionState, RiskSpec, Settlement,
    fund_shortfall, initial_margin, settle_fill,
};
pub use risk_loop::{
    FundingApplication, FundingEffect, FundingPayment, LiqAccount, LiqMove, LiquidationFill,
    LiquidationSettled, RestingReduceOnly, funding_effect,
};
pub use trigger::{TriggerDecision, TriggerExpiry, TriggerOrder, TriggerTick};

/// How long an order operation waits for the engine's answer before 202 (XAP-5).
pub const ANSWER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(1);

/// How far the clocks of the api processes and of the event log may disagree (FUT-12, SPT-14). The
/// sweep resolves a `pending` order only once its place deadline plus this margin is past: a place
/// command the log stores after that has a log time past the deadline, so the engine rejects it
/// (`deadline_passed`) and it never fills on a released hold.
pub const PLACE_CLOCK_SKEW: std::time::Duration = std::time::Duration::from_secs(5);

/// The stored reason of an order whose place command reached no book (FUT-12).
pub const ENGINE_UNAVAILABLE: &str = "engine_unavailable";

/// The stored reject reason of an outcome that reached no book (FUT-12, SPT-12): `None` for one
/// that did (`Events`) or concerns no order (`Open`).
pub fn bookless_reason(outcome: &Outcome) -> Option<&'static str> {
    match outcome {
        Outcome::UnknownSymbol => Some("unknown_symbol"),
        Outcome::Malformed => Some("malformed"),
        Outcome::Events(_) | Outcome::Open => None,
    }
}

/// Highest engine order id of a member order: liquidation orders use the ids at and above bit 63
/// (RSK-24), so the gateway's ids stay below it.
pub const MAX_ORDER_ID: u64 = (1 << 63) - 1;

/// True for the id of a liquidation order (bit 63 set, RSK-24): the risk service placed it.
pub const fn is_liquidation_order(id: u64) -> bool {
    id > MAX_ORDER_ID
}

/// An engine order id as stored in a BIGINT column: a gateway id as it is, a liquidation id (bit
/// 63 set) as its two's-complement, a negative number (FUT-13, RSK-24).
pub const fn stored_order_id(id: u64) -> i64 {
    i64::from_be_bytes(id.to_be_bytes())
}

/// The ledger key of the liquidation entry of one fill of the perp stream (RSK-25, LED-20).
pub fn liquidation_key(symbol: &str, shard: i32, seq: i64, index: usize) -> String {
    format!("liquidation:{symbol}:{shard}:{seq}:{index}")
}

/// The leverage of a member on a symbol before the member sets one (FUT-15): 10×, or the
/// market's max when lower.
pub const DEFAULT_LEVERAGE: u32 = 10;

/// The ledger reference of an order's hold (FUT-12).
pub fn hold_reference(order_id: u64) -> String {
    format!("futures:order:{order_id}")
}

/// The idempotency key of the release of an order's hold (FUT-12, FUT-13): one release per order,
/// whoever ends it first (the gateway, the projector or the sweep).
pub fn release_key(order_id: i64) -> String {
    format!("futures:order:{order_id}:release")
}

/// The system ledger account of the realized `PnL` of `symbol` (FUT-13): the counterparty of every
/// member's realized profit and loss on the symbol.
///
/// The ledger bounds a system account suffix to 12 characters of `A-Z0-9` while a perp symbol may
/// have 20 (FUT-11): a symbol of up to 12 characters is the suffix, a longer one is its first 4
/// characters and 8 base-36 digits of the FNV-1a hash of the whole symbol (deterministic, so the
/// same market always posts to the same account).
pub fn pnl_account(symbol: &str) -> String {
    const MAX: usize = 12;
    if symbol.len() <= MAX {
        return format!("pnl:{symbol}");
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in symbol.bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    let mut digits = [b'0'; 8];
    for d in digits.iter_mut().rev() {
        *d = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"[usize::try_from(hash % 36).unwrap_or(0)];
        hash /= 36;
    }
    let head: String = symbol.chars().take(MAX - digits.len()).collect();
    format!("pnl:{head}{}", String::from_utf8_lossy(&digits))
}

/// The system ledger account of the exchange's fees (SPT-27).
pub const FEES_ACCOUNT: &str = "fees";

/// The system ledger account of the insurance fund of a settle asset (RSK-21, RSK-31).
pub fn insurance_account(asset_code: &str) -> String {
    format!("insurance:{asset_code}")
}

#[cfg(test)]
mod tests {
    use super::{Outcome, bookless_reason};

    #[test]
    fn each_bookless_outcome_keeps_its_own_reason() {
        assert_eq!(
            bookless_reason(&Outcome::UnknownSymbol),
            Some("unknown_symbol")
        );
        assert_eq!(bookless_reason(&Outcome::Malformed), Some("malformed"));
        assert_eq!(bookless_reason(&Outcome::Events(Vec::new())), None);
        assert_eq!(bookless_reason(&Outcome::Open), None);
    }
}
