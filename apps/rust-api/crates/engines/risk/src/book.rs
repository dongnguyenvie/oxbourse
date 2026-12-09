//! The positions of one symbol by member (FUT-2, RSK-2).

use std::collections::BTreeMap;

use oxb_engine_matching::{Lots, MemberId, Side, Ticks, Trade};

use crate::{ContractUnits, FillEffect, Position, RiskError};

/// What a trade did to one member's position: the position before and after and the
/// [`FillEffect`] with the realized `PnL` to post (RSK-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionChange {
    /// The member whose position changed.
    pub member: MemberId,
    /// The side of the member's order in the trade.
    pub side: Side,
    /// The position before the fill.
    pub before: Position,
    /// The position after the fill.
    pub after: Position,
    /// What the fill did.
    pub effect: FillEffect,
}

/// The net positions of one perp symbol, one per member (one-way mode, FUT-2). Flat positions are
/// not stored; iteration is in member order, so a scan over the book is deterministic (RSK-23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionBook {
    units: ContractUnits,
    positions: BTreeMap<MemberId, Position>,
}

impl PositionBook {
    /// An empty book in `units`.
    pub fn new(units: ContractUnits) -> Self {
        Self {
            units,
            positions: BTreeMap::new(),
        }
    }

    /// The symbol's contract units.
    pub fn units(&self) -> ContractUnits {
        self.units
    }

    /// The member's position, flat when none is held.
    pub fn position(&self, member: MemberId) -> Position {
        self.positions
            .get(&member)
            .copied()
            .unwrap_or(Position::FLAT)
    }

    /// The open positions in member order.
    pub fn iter(&self) -> impl Iterator<Item = (MemberId, Position)> + '_ {
        self.positions.iter().map(|(m, p)| (*m, *p))
    }

    /// Number of open positions.
    pub fn len(&self) -> usize {
        self.positions.len()
    }

    /// True when every position is flat.
    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// Sets a member's position (a snapshot restore); a flat position removes the entry.
    pub fn restore(&mut self, member: MemberId, position: Position) {
        if position.is_flat() {
            self.positions.remove(&member);
        } else {
            self.positions.insert(member, position);
        }
    }

    /// Applies one fill of `lots` at `price` on `side` for `member` (RSK-2, RSK-5); see [`Position::apply_fill`].
    ///
    /// # Errors
    /// As [`Position::apply_fill`]; the book is unchanged after an error.
    pub fn apply_fill(
        &mut self,
        member: MemberId,
        side: Side,
        price: Ticks,
        lots: Lots,
    ) -> Result<PositionChange, RiskError> {
        let before = self.position(member);
        let mut after = before;
        let effect = after.apply_fill(self.units, side, price, lots)?;
        self.restore(member, after);
        Ok(PositionChange {
            member,
            side,
            before,
            after,
            effect,
        })
    }

    /// Applies both sides of a matching trade: the taker on `taker_side`, then the maker on the
    /// opposite side, at the trade price and size. Returns `[taker, maker]`.
    ///
    /// # Errors
    /// As [`Position::apply_fill`]; the book is unchanged after an error (both sides or neither).
    pub fn apply_trade(&mut self, trade: &Trade) -> Result<[PositionChange; 2], RiskError> {
        let mut next = self.clone_pair(trade.taker_member, trade.maker_member);
        let taker = next.apply_fill(
            trade.taker_member,
            trade.taker_side,
            trade.price,
            trade.size,
        )?;
        let maker = next.apply_fill(
            trade.maker_member,
            trade.taker_side.opposite(),
            trade.price,
            trade.size,
        )?;
        for member in [trade.taker_member, trade.maker_member] {
            self.restore(member, next.position(member));
        }
        Ok([taker, maker])
    }

    /// A book holding only the two members' positions, to apply a trade without touching `self`
    /// until both sides succeed.
    fn clone_pair(&self, a: MemberId, b: MemberId) -> Self {
        let mut pair = Self::new(self.units);
        for member in [a, b] {
            pair.restore(member, self.position(member));
        }
        pair
    }
}
