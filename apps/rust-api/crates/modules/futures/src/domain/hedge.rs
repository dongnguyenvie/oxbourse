//! Hedge mode (RSK-53): the side of a position and what an order on it does. One-way mode keeps one
//! net position per member and symbol (`both`, FUT-2); hedge mode keeps a `long` and a `short`
//! position, each an isolated position of its own, and an order names the one it trades.

use super::order::Side;

/// The position an order trades and a position row is (RSK-53).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PositionSide {
    /// One-way mode: the net position (FUT-2).
    Both,
    /// Hedge mode: the long position (size ≥ 0).
    Long,
    /// Hedge mode: the short position (size ≤ 0).
    Short,
}

impl PositionSide {
    /// The stored text.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Both => "both",
            Self::Long => "long",
            Self::Short => "short",
        }
    }

    /// The side of stored text; `None` for anything else.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "both" => Some(Self::Both),
            "long" => Some(Self::Long),
            "short" => Some(Self::Short),
            _ => None,
        }
    }

    /// The compat spelling (`BOTH`, `LONG`, `SHORT`, XAP-36).
    pub const fn as_compat(self) -> &'static str {
        match self {
            Self::Both => "BOTH",
            Self::Long => "LONG",
            Self::Short => "SHORT",
        }
    }

    /// True for a hedge-mode side.
    pub const fn is_hedge(self) -> bool {
        !matches!(self, Self::Both)
    }

    /// The order side that opens or adds to this hedge position; `None` for `both`.
    pub const fn opening_side(self) -> Option<Side> {
        match self {
            Self::Both => None,
            Self::Long => Some(Side::Buy),
            Self::Short => Some(Side::Sell),
        }
    }

    /// True when an order on `side` reduces this hedge position (a sell on `long`, a buy on
    /// `short`): it is reduce-only by construction (RSK-53). Never for `both`.
    pub fn closes(self, side: Side) -> bool {
        self.opening_side().is_some_and(|open| open != side)
    }

    /// The hedge position a fill on `side` opens (`long` for a buy, `short` for a sell).
    pub const fn opened_by(side: Side) -> Self {
        match side {
            Side::Buy => Self::Long,
            Side::Sell => Self::Short,
        }
    }

    /// The hedge position a fill on `side` closes (`short` for a buy, `long` for a sell): what a
    /// liquidation order on `side` closes (RSK-24, RSK-53).
    pub const fn closed_by(side: Side) -> Self {
        match side {
            Side::Buy => Self::Short,
            Side::Sell => Self::Long,
        }
    }

    /// The other hedge side; `both` stays `both`.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Both => Self::Both,
            Self::Long => Self::Short,
            Self::Short => Self::Long,
        }
    }
}

/// The side an order of a member trades (RSK-53): in one-way mode only `both` (an absent side is
/// `both`); in hedge mode `long` or `short`, required. `None` when the side does not fit the mode.
pub fn order_side_for_mode(dual_side: bool, asked: Option<PositionSide>) -> Option<PositionSide> {
    match (dual_side, asked) {
        (false, None | Some(PositionSide::Both)) => Some(PositionSide::Both),
        (true, Some(s @ (PositionSide::Long | PositionSide::Short))) => Some(s),
        _ => None,
    }
}

/// How a fill of `lots` on a hedge position of `held` lots splits (RSK-53): the lots that close
/// it and the lots left over. An order that closes a hedge position is reduce-only, so the rest
/// is zero unless two closing orders raced; the rest opens the other hedge position (the fill's
/// own direction), never a flip of this one.
pub const fn hedge_split(held: u64, lots: u64) -> (u64, u64) {
    let close = if lots < held { lots } else { held };
    (close, lots - close)
}
