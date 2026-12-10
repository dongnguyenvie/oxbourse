//! The matching engine as the futures module sees it (FUT-6, SPT-7, SPT-23): the orders it takes on
//! the perp shards (`cmd.perp.<shard>`) and the events it answers, in the module's own types.
//! `oxb_app` maps them to and from `oxb_engine_matching` (a module never depends on an engine,
//! ENG-581). Perp fees are not the engine's: a perp symbol is opened with zero fee rates and the
//! settlement charges the fee in the settle asset (FUT-13).

use uuid::Uuid;

use super::order::{OrderStatus, Side, TimeInForce};

/// Basis-point denominator: 10 000 bps = 100 %.
pub const BPS_DENOM: u32 = 10_000;

/// The engine units of a perp market (FUT-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketSpec {
    /// Settle minor units of one lot at a price of one tick.
    pub quote_per_tick_lot: u128,
    pub market_max_slippage_bps: u32,
}

impl MarketSpec {
    /// Settle minor units of `lots` at `ticks`; `None` on overflow.
    pub fn value(&self, ticks: u64, lots: u64) -> Option<u128> {
        u128::from(ticks)
            .checked_mul(u128::from(lots))?
            .checked_mul(self.quote_per_tick_lot)
    }
}

/// What an order asks the engine for: every perp order is a limit order (a market order is an IOC
/// at its slippage cap, FUT-12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderKind {
    Limit {
        ticks: u64,
        lots: u64,
        tif: TimeInForce,
    },
}

/// An order for the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineOrder {
    pub id: u64,
    pub member: Uuid,
    pub side: Side,
    pub kind: OrderKind,
    /// The order's place deadline, ms since the Unix epoch (FUT-12, SPT-14): a gateway order's
    /// place command carries it (`PlaceUntil`) and the engine rejects one the log stores after it
    /// (`deadline_passed`), so it never reaches the book. `None` for a fired conditional order,
    /// sent again under its message id until it is on the log (FUT-19).
    pub deadline_ms: Option<u64>,
}

/// One fill (SPT-7 `Trade`), at the maker's price.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fill {
    pub maker_order: u64,
    pub maker_member: Uuid,
    pub taker_order: u64,
    pub taker_member: Uuid,
    pub taker_side: Side,
    pub ticks: u64,
    pub lots: u64,
    /// Settle minor units that moved (notional).
    pub quote: u128,
}

/// An engine event (SPT-7), as far as orders and fills go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineEvent {
    Accepted {
        order: u64,
    },
    Rejected {
        order: u64,
        reason: &'static str,
    },
    Fill(Fill),
    Rested {
        order: u64,
    },
    /// The remainder left unfilled: `canceled` (user, self-trade) or `expired`.
    Cancelled {
        order: u64,
        member: Uuid,
        status: OrderStatus,
    },
    Done {
        order: u64,
    },
    CancelRejected {
        order: u64,
    },
}

/// What one command record produced (SPT-23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// A book command's events (possibly none).
    Events(Vec<EngineEvent>),
    /// An `Open` outcome: nothing for orders.
    Open,
    /// The command named a symbol not open on its shard.
    UnknownSymbol,
    /// The command record did not decode.
    Malformed,
}

/// One event record of a perp shard (SPT-23): the outcome of the command of the same sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub seq: u64,
    pub symbol: Option<String>,
    pub outcome: Outcome,
}
