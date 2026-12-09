//! One net position and the `PnL` of its fills (FUT-2, RSK-2, RSK-4, RSK-5).

use oxb_engine_matching::{Lots, Side, SymbolSpec, Ticks};
use oxb_kernel_money::{Amount, Decimal};

use crate::RiskError;

/// The money unit of a perp symbol: settle-asset (USDT) minor units of one lot at one tick
/// (FUT-1). The same constant as the symbol's matching [`SymbolSpec::quote_per_tick_lot`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractUnits {
    quote_per_tick_lot: i128,
}

impl ContractUnits {
    /// Units of `quote_per_tick_lot` minor units per lot per tick.
    ///
    /// # Errors
    /// [`RiskError::ZeroUnit`] for zero, [`RiskError::Overflow`] above `i128::MAX`.
    pub fn new(quote_per_tick_lot: u128) -> Result<Self, RiskError> {
        if quote_per_tick_lot == 0 {
            return Err(RiskError::ZeroUnit);
        }
        let quote_per_tick_lot =
            i128::try_from(quote_per_tick_lot).map_err(|_| RiskError::Overflow)?;
        Ok(Self { quote_per_tick_lot })
    }

    /// The units of a matching spec.
    ///
    /// # Errors
    /// As [`ContractUnits::new`].
    pub fn from_spec(spec: &SymbolSpec) -> Result<Self, RiskError> {
        Self::new(spec.quote_per_tick_lot)
    }

    /// Settle minor units of one lot at one tick.
    pub const fn quote_per_tick_lot(self) -> i128 {
        self.quote_per_tick_lot
    }

    /// The value of `size` lots at `price`: `price × size × quote_per_tick_lot`, exact.
    ///
    /// # Errors
    /// [`RiskError::Overflow`].
    pub fn value(self, price: Ticks, size: Lots) -> Result<Amount, RiskError> {
        i128::from(price.0)
            .checked_mul(i128::from(size.0))
            .and_then(|v| v.checked_mul(self.quote_per_tick_lot))
            .map(Amount::from_minor)
            .ok_or(RiskError::Overflow)
    }
}

/// The direction of an open position (one-way mode, FUT-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Direction {
    /// Bought: gains when the price rises.
    Long,
    /// Sold: gains when the price falls.
    Short,
}

impl Direction {
    /// The direction a fill on `side` opens or adds to.
    pub const fn of(side: Side) -> Self {
        match side {
            Side::Buy => Self::Long,
            Side::Sell => Self::Short,
        }
    }

    /// The other direction.
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Long => Self::Short,
            Self::Short => Self::Long,
        }
    }

    /// The order side that closes a position of this direction.
    pub const fn closing_side(self) -> Side {
        match self {
            Self::Long => Side::Sell,
            Self::Short => Side::Buy,
        }
    }
}

/// What one fill did to a position (RSK-2, RSK-5). A fill against the position closes first
/// (`closed`), and the size left over opens the other direction (`opened`); a fill in the
/// position's direction only opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FillEffect {
    /// Lots that closed part or all of the position (zero when the fill added to it).
    pub closed: Lots,
    /// Lots that opened or increased a position in the fill's direction.
    pub opened: Lots,
    /// `PnL` realized by `closed`, in settle minor units, to post to the ledger (RSK-2); zero when
    /// nothing closed. Exact: no rounding beyond the entry-value share of RSK-4.
    pub realized_pnl: Amount,
    /// Entry value the close removed from the position (RSK-4).
    pub entry_value_closed: Amount,
}

/// One member's net position on one symbol (one-way mode, FUT-2).
///
/// Held as a direction, a size and the **entry value**: the settle minor units paid to open the
/// size still held (Σ `price × size × quote_per_tick_lot` of the opening fills, less the share
/// reductions removed, RSK-4). A flat position has size zero, entry value zero and no direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Position {
    open: Option<Open>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Open {
    direction: Direction,
    size: Lots,
    entry_value: Amount,
}

impl Position {
    /// A flat position.
    pub const FLAT: Self = Self { open: None };

    /// A position restored from its stored fields (a snapshot, a replay check).
    ///
    /// # Errors
    /// [`RiskError::InvalidPosition`] when `size` is zero and `entry_value` is not, or `size` is
    /// above zero and `entry_value` is not.
    pub fn restore(
        direction: Direction,
        size: Lots,
        entry_value: Amount,
    ) -> Result<Self, RiskError> {
        match (size.0, entry_value.minor()) {
            (0, 0) => Ok(Self::FLAT),
            (0, _) => Err(RiskError::InvalidPosition),
            (_, v) if v <= 0 => Err(RiskError::InvalidPosition),
            _ => Ok(Self {
                open: Some(Open {
                    direction,
                    size,
                    entry_value,
                }),
            }),
        }
    }

    /// True when no size is held.
    pub const fn is_flat(&self) -> bool {
        self.open.is_none()
    }

    /// The direction, `None` when flat.
    pub fn direction(&self) -> Option<Direction> {
        self.open.map(|o| o.direction)
    }

    /// The size held, zero when flat.
    pub fn size(&self) -> Lots {
        self.open.map_or(Lots(0), |o| o.size)
    }

    /// The entry value in settle minor units (RSK-4), zero when flat.
    pub fn entry_value(&self) -> Amount {
        self.open.map_or(Amount::ZERO, |o| o.entry_value)
    }

    /// The average entry price in ticks, `entry_value / (size × quote_per_tick_lot)`, for display
    /// and liquidation-price formulas; `None` when flat. `PnL` never uses it: it uses the exact entry
    /// value (RSK-4). The quotient carries `Decimal`'s 28 significant digits.
    ///
    /// # Errors
    /// [`RiskError::Overflow`] when a value does not fit a `Decimal`.
    pub fn entry_price(&self, units: ContractUnits) -> Result<Option<Decimal>, RiskError> {
        let Some(o) = self.open else {
            return Ok(None);
        };
        let per_tick = i128::from(o.size.0)
            .checked_mul(units.quote_per_tick_lot)
            .ok_or(RiskError::Overflow)?;
        let num = Decimal::try_from_i128_with_scale(o.entry_value.minor(), 0)
            .map_err(|_| RiskError::Overflow)?;
        let den =
            Decimal::try_from_i128_with_scale(per_tick, 0).map_err(|_| RiskError::Overflow)?;
        num.checked_div(den).map(Some).ok_or(RiskError::Overflow)
    }

    /// The notional at `mark`: `size × mark × quote_per_tick_lot`, zero when flat (RSK-3).
    ///
    /// # Errors
    /// [`RiskError::Overflow`].
    pub fn notional(&self, units: ContractUnits, mark: Ticks) -> Result<Amount, RiskError> {
        units.value(mark, self.size())
    }

    /// Unrealized `PnL` at `mark` (RSK-2): `notional − entry value` for a long, `entry value −
    /// notional` for a short, i.e. `size × (mark − entry)` and `size × (entry − mark)` exactly;
    /// zero when flat.
    ///
    /// # Errors
    /// [`RiskError::ZeroPrice`] for a zero mark, [`RiskError::Overflow`].
    pub fn unrealized_pnl(&self, units: ContractUnits, mark: Ticks) -> Result<Amount, RiskError> {
        if mark.0 == 0 {
            return Err(RiskError::ZeroPrice);
        }
        let Some(o) = self.open else {
            return Ok(Amount::ZERO);
        };
        let at_mark = units.value(mark, o.size)?;
        let pnl = match o.direction {
            Direction::Long => at_mark.checked_sub(o.entry_value),
            Direction::Short => o.entry_value.checked_sub(at_mark),
        };
        pnl.map_err(|_| RiskError::Overflow)
    }

    /// Applies a fill of `size` lots at `price` on `order_side` (RSK-2, RSK-5) and returns what it did.
    ///
    /// - Flat or same direction: the size and the entry value grow by the fill.
    /// - Opposite direction: `min(size, held)` closes. A full close removes the whole entry value;
    ///   a partial close removes `entry value × closed / held`, rounded up for a long and down for
    ///   a short, so the realized `PnL` rounds against the member (RSK-4, EXC-11). Realized `PnL` is
    ///   `close value − removed` for a long and `removed − close value` for a short.
    /// - A fill larger than the position closes it in full and opens the rest in the fill's
    ///   direction at the fill price (a flip, RSK-5).
    ///
    /// # Errors
    /// [`RiskError::ZeroSize`], [`RiskError::ZeroPrice`], [`RiskError::Overflow`]; the position is
    /// unchanged after an error.
    pub fn apply_fill(
        &mut self,
        units: ContractUnits,
        order_side: Side,
        price: Ticks,
        size: Lots,
    ) -> Result<FillEffect, RiskError> {
        if size.0 == 0 {
            return Err(RiskError::ZeroSize);
        }
        if price.0 == 0 {
            return Err(RiskError::ZeroPrice);
        }
        let direction = Direction::of(order_side);
        let (next, effect) = match self.open {
            None => (
                Open {
                    direction,
                    size,
                    entry_value: units.value(price, size)?,
                },
                FillEffect {
                    closed: Lots(0),
                    opened: size,
                    realized_pnl: Amount::ZERO,
                    entry_value_closed: Amount::ZERO,
                },
            ),
            Some(o) if o.direction == direction => (
                Open {
                    direction,
                    size: Lots(o.size.0.checked_add(size.0).ok_or(RiskError::Overflow)?),
                    entry_value: o
                        .entry_value
                        .checked_add(units.value(price, size)?)
                        .map_err(|_| RiskError::Overflow)?,
                },
                FillEffect {
                    closed: Lots(0),
                    opened: size,
                    realized_pnl: Amount::ZERO,
                    entry_value_closed: Amount::ZERO,
                },
            ),
            Some(o) => return self.reduce(units, o, price, size),
        };
        self.open = Some(next);
        Ok(effect)
    }

    /// The opposite-direction half of [`Position::apply_fill`].
    fn reduce(
        &mut self,
        units: ContractUnits,
        o: Open,
        price: Ticks,
        size: Lots,
    ) -> Result<FillEffect, RiskError> {
        let closed = Lots(size.0.min(o.size.0));
        let opened = Lots(size.0 - closed.0);
        let removed = if closed == o.size {
            o.entry_value
        } else {
            share(
                o.entry_value,
                closed,
                o.size,
                o.direction == Direction::Long,
            )?
        };
        let close_value = units.value(price, closed)?;
        let realized_pnl = match o.direction {
            Direction::Long => close_value.checked_sub(removed),
            Direction::Short => removed.checked_sub(close_value),
        }
        .map_err(|_| RiskError::Overflow)?;
        let next = if opened.0 > 0 {
            Some(Open {
                direction: o.direction.opposite(),
                size: opened,
                entry_value: units.value(price, opened)?,
            })
        } else if closed == o.size {
            None
        } else {
            Some(Open {
                direction: o.direction,
                size: Lots(o.size.0 - closed.0),
                entry_value: o
                    .entry_value
                    .checked_sub(removed)
                    .map_err(|_| RiskError::Overflow)?,
            })
        };
        self.open = next;
        Ok(FillEffect {
            closed,
            opened,
            realized_pnl,
            entry_value_closed: removed,
        })
    }
}

/// `value × part / whole` for `0 < part < whole` and a non-negative `value`, rounded up when `up`
/// and down otherwise (RSK-4).
fn share(value: Amount, part: Lots, whole: Lots, up: bool) -> Result<Amount, RiskError> {
    let product = value
        .minor()
        .checked_mul(i128::from(part.0))
        .ok_or(RiskError::Overflow)?;
    let whole = i128::from(whole.0);
    let (q, r) = (product / whole, product % whole);
    let q = if up && r != 0 { q + 1 } else { q };
    Ok(Amount::from_minor(q))
}
