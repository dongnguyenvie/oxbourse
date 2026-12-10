//! The matching engine as the spot module sees it (SPT-1, SPT-2, SPT-7, SPT-23): its units, the
//! orders it takes and the events it answers, in the module's own types. `oxb_app` maps them to
//! and from `oxb_engine_matching` (a module never depends on an engine, ENG-581).

use uuid::Uuid;

use super::order::{OrderStatus, Side, TimeInForce};

/// Basis-point denominator: 10 000 bps = 100 %.
pub const BPS_DENOM: u32 = 10_000;

/// The engine units and rates of a market (SPT-6, SPT-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketSpec {
    /// Base minor units in one lot.
    pub base_per_lot: u128,
    /// Quote minor units of one lot at a price of one tick.
    pub quote_per_tick_lot: u128,
    pub maker_fee_bps: u32,
    pub taker_fee_bps: u32,
    pub market_max_slippage_bps: u32,
}

impl MarketSpec {
    /// Base minor units of `lots`; `None` on overflow.
    pub fn base_amount(&self, lots: u64) -> Option<u128> {
        u128::from(lots).checked_mul(self.base_per_lot)
    }

    /// Quote minor units of `lots` at `ticks`; `None` on overflow.
    pub fn quote_amount(&self, ticks: u64, lots: u64) -> Option<u128> {
        u128::from(ticks)
            .checked_mul(u128::from(lots))?
            .checked_mul(self.quote_per_tick_lot)
    }
}

/// What an order asks the engine for (SPT-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderKind {
    /// `LIMIT` at `ticks` for `lots`.
    Limit {
        ticks: u64,
        lots: u64,
        tif: TimeInForce,
    },
    /// `MARKET` by size.
    MarketBase { lots: u64 },
    /// `MARKET` spending up to this many quote minor units (a buy).
    MarketQuote { minor: u128 },
}

/// An order for the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineOrder {
    pub id: u64,
    pub member: Uuid,
    pub side: Side,
    pub kind: OrderKind,
    /// The order's place deadline, ms since the Unix epoch (SPT-14): a place command the log
    /// stores after it is rejected `expired` and never reaches the book.
    pub deadline_ms: u64,
}

/// Which asset of the market an amount is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asset {
    Base,
    Quote,
}

/// One fill (SPT-7 `Trade`), at the maker's price; each fee in the asset its side received.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fill {
    pub maker_order: u64,
    pub maker_member: Uuid,
    pub taker_order: u64,
    pub taker_member: Uuid,
    pub taker_side: Side,
    pub ticks: u64,
    pub lots: u64,
    /// Quote minor units that moved.
    pub quote: u128,
    pub maker_fee: (Asset, u128),
    pub taker_fee: (Asset, u128),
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

/// One event record of a shard (SPT-23): the outcome of the command of the same sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub seq: u64,
    pub symbol: Option<String>,
    pub outcome: Outcome,
}
