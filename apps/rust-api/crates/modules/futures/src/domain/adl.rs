//! Auto-deleveraging (RSK-52) as the module applies it: the risk service decides an ADL (the
//! bankrupt position, its bankruptcy price and the ranked opposite positions with the lots each
//! gives) and records it with the marks it used; [`AdlExecution`] is that decision, applied once
//! by the futures module against the positions as they are then. Integer minor units and lots
//! only (EXC-10).

use uuid::Uuid;

use super::hedge::PositionSide;

/// One position of an ADL: the member, the side of its row (`both` one-way, `long` / `short` in
/// hedge mode, RSK-53) and the lots it closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdlLeg {
    pub member: Uuid,
    pub side: PositionSide,
    pub lots: u64,
}

/// An ADL decision to apply (RSK-52): the bankrupt position (`long` its direction) closes at
/// `ticks`, its bankruptcy price, against the `reductions`, in queue order, each closing its
/// lots at the same price.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdlExecution {
    /// The decision id, `adl:<SYMBOL>:<mark seq>:<member>:<side>`, recorded once applied.
    pub id: String,
    pub symbol: String,
    /// The bankrupt position is a long.
    pub long: bool,
    pub bankrupt: AdlLeg,
    /// The bankruptcy price, ticks.
    pub ticks: u64,
    pub reductions: Vec<AdlLeg>,
}

impl AdlExecution {
    /// The decision id of the ADL of `member`'s `side` on `symbol` at mark tick `mark_seq`.
    pub fn id_of(symbol: &str, mark_seq: u64, member: Uuid, side: PositionSide) -> String {
        format!("adl:{symbol}:{mark_seq}:{member}:{}", side.as_str())
    }

    /// The ledger key of the entry of `leg` (LED-20): `<id>:<member>:<side>`.
    pub fn key(&self, leg: &AdlLeg) -> String {
        format!("{}:{}:{}", self.id, leg.member, leg.side.as_str())
    }
}

/// What an ADL applied (RSK-52): the lots the bankrupt position closed (less than planned when
/// the positions moved since the decision) and the shortfall of the fund it found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AdlApplied {
    pub lots: u64,
    pub shortfall: i128,
}
