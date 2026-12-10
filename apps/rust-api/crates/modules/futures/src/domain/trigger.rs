//! Conditional orders as the risk service's trigger book sees them (FUT-6..8, FUT-18, FUT-19):
//! the stored untriggered orders of a symbol, the tick that is evaluated, and what the book decided
//! for each order. `oxb_app` maps them to and from `oxb_engine_risk::TriggerBook` (ENG-581).

use uuid::Uuid;

use super::hedge::PositionSide;
use super::order::{OrderType, Side, TimeInForce, WorkingType};

/// One untriggered order of a symbol (FUT-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerOrder {
    pub id: u64,
    pub member: Uuid,
    pub side: Side,
    /// A conditional type.
    pub order_type: OrderType,
    pub stop_ticks: u64,
    pub working_type: WorkingType,
    /// Lots; `None` closes the whole position at trigger (FUT-8).
    pub lots: Option<u64>,
    pub reduce_only: bool,
    /// The limit price and time in force of a stop-limit order.
    pub limit: Option<(u64, TimeInForce)>,
    /// The order a TP/SL is attached to (FUT-8).
    pub parent: Option<u64>,
    /// Attached to no order, or its parent has filled (FUT-8): only armed orders fire.
    pub armed: bool,
    /// The position side it trades (RSK-53): the trigger book of that side evaluates it.
    pub position_side: PositionSide,
}

/// One price tick the trigger book is evaluated on (FUT-6): a mark tick of `evt.mark_<symbol>.0`
/// or the last trade price of a record of `evt.perp.<shard>`, with its sequence in that stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TriggerTick {
    pub working_type: WorkingType,
    pub ticks: u64,
    pub seq: u64,
}

impl TriggerTick {
    /// The message id of the place command of order `id` fired by this tick (FUT-7, EXC-21).
    pub fn msg_id(&self, symbol: &str, id: u64) -> String {
        format!(
            "trigger:{symbol}:{}:{}:{id}",
            self.working_type.as_str(),
            self.seq
        )
    }
}

/// Why an untriggered order went without firing (FUT-8, FUT-10, RSK-24); stored as its
/// `reject_reason`, the order `expired`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerExpiry {
    /// A reduce-only order fired on a flat position or one on its own side (FUT-4).
    ReduceOnly,
    /// The other order of its TP/SL group fired (FUT-8).
    Oco,
    /// Its parent order ended without a fill (FUT-8).
    ParentEnded,
    /// The position it closes went flat (FUT-8).
    PositionClosed,
    /// A liquidation of the member's position (RSK-24).
    Liquidation,
    /// An order that may open fired with a hold that covers none of its lots against the
    /// position then (RSK-7, FUT-19).
    Margin,
}

impl TriggerExpiry {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReduceOnly => "reduce_only",
            Self::Oco => "oco",
            Self::ParentEnded => "parent_ended",
            Self::PositionClosed => "position_closed",
            Self::Liquidation => "liquidation",
            Self::Margin => "insufficient_margin",
        }
    }
}

/// What the trigger book decided for one order on a tick, in the book's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerDecision {
    /// Submit the order with `lots` (a reduce-only order resized to the position, FUT-10).
    Fire { id: u64, lots: u64 },
    /// The order goes without firing.
    Expire { id: u64, reason: TriggerExpiry },
}
