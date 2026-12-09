//! Isolated margin: leverage, brackets, order margin, add/remove margin, free collateral and the
//! liquidation and bankruptcy prices (FUT-5, RSK-3, RSK-6, RSK-7, RSK-10..13).
//!
//! Every amount is an integer count of settle minor units; every division rounds against the
//! member (EXC-11): initial margin, maintenance margin and fees round up, and the margin a member
//! may take back rounds down.

use oxb_engine_matching::{Lots, Side, Ticks};
use oxb_kernel_money::Amount;

use crate::RiskError;
use crate::position::{ContractUnits, Direction, Position};

/// Basis-point denominator: 10 000 bps = 100 %.
const BPS: i128 = 10_000;
/// Default max leverage of a perp symbol, 20× (FUT-1).
pub const DEFAULT_MAX_LEVERAGE: u32 = 20;
/// Default maintenance margin rate, 0.5 % = 50 bps (RSK-3).
pub const DEFAULT_MMR_BPS: u32 = 50;

/// A position's leverage, a whole multiple from 1× (RSK-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Leverage(u32);

impl Leverage {
    /// `times`× leverage.
    ///
    /// # Errors
    /// [`RiskError::InvalidLeverage`] for zero.
    pub const fn new(times: u32) -> Result<Self, RiskError> {
        if times == 0 {
            return Err(RiskError::InvalidLeverage);
        }
        Ok(Self(times))
    }

    /// The multiple.
    pub const fn get(self) -> u32 {
        self.0
    }
}

/// One notional bracket of a symbol (RSK-6; v2 adds brackets, RSK-50).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bracket {
    /// Highest notional (inclusive) of the bracket, `None` for the last, unbounded one.
    pub notional_cap: Option<Amount>,
    /// The highest leverage a position whose notional falls in the bracket may use.
    pub max_leverage: Leverage,
    /// Maintenance margin rate of the bracket in bps.
    pub mmr_bps: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Row {
    bracket: Bracket,
    /// `Σ cap_(j−1) × (mmr_j − mmr_(j−1))` over the brackets below, in minor units × 10 000: the
    /// deduction that keeps the maintenance margin continuous across a bracket edge (RSK-6).
    offset: i128,
}

/// The margin brackets of one symbol, ascending by notional (RSK-6). v1 symbols have one
/// unbounded bracket ([`MarginTiers::single`]); the table already takes several (RSK-50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarginTiers {
    rows: Vec<Row>,
}

impl Default for MarginTiers {
    /// One bracket, 20× and 0.5 % (FUT-1, RSK-3).
    fn default() -> Self {
        Self {
            rows: vec![Row {
                bracket: Bracket {
                    notional_cap: None,
                    max_leverage: Leverage(DEFAULT_MAX_LEVERAGE),
                    mmr_bps: DEFAULT_MMR_BPS,
                },
                offset: 0,
            }],
        }
    }
}

impl MarginTiers {
    /// One unbounded bracket (v1).
    ///
    /// # Errors
    /// As [`MarginTiers::new`].
    pub fn single(max_leverage: Leverage, mmr_bps: u32) -> Result<Self, RiskError> {
        Self::new(vec![Bracket {
            notional_cap: None,
            max_leverage,
            mmr_bps,
        }])
    }

    /// A bracket table (RSK-6).
    ///
    /// # Errors
    /// [`RiskError::InvalidTiers`] unless: at least one bracket; caps positive and strictly
    /// ascending with only the last unbounded; max leverage non-increasing and MMR non-decreasing
    /// up the table; and in each bracket `mmr_bps × max_leverage < 10 000` (the maintenance margin
    /// stays below the initial margin, so a position just opened is never liquidatable).
    /// [`RiskError::Overflow`].
    pub fn new(brackets: Vec<Bracket>) -> Result<Self, RiskError> {
        let last = brackets
            .len()
            .checked_sub(1)
            .ok_or(RiskError::InvalidTiers)?;
        let mut rows: Vec<Row> = Vec::with_capacity(brackets.len());
        for (i, b) in brackets.into_iter().enumerate() {
            let bounded_ok = match b.notional_cap {
                None => i == last,
                Some(cap) => i != last && cap.minor() > 0,
            };
            if !bounded_ok || u64::from(b.mmr_bps) * u64::from(b.max_leverage.0) >= 10_000 {
                return Err(RiskError::InvalidTiers);
            }
            let offset = match rows.last() {
                None => 0,
                Some(prev) => {
                    let prev_cap = prev.bracket.notional_cap.ok_or(RiskError::InvalidTiers)?;
                    let ascending = b.notional_cap.is_none_or(|cap| cap > prev_cap);
                    if !ascending
                        || b.max_leverage > prev.bracket.max_leverage
                        || b.mmr_bps < prev.bracket.mmr_bps
                    {
                        return Err(RiskError::InvalidTiers);
                    }
                    let step = i128::from(b.mmr_bps - prev.bracket.mmr_bps);
                    prev_cap
                        .minor()
                        .checked_mul(step)
                        .and_then(|d| prev.offset.checked_add(d))
                        .ok_or(RiskError::Overflow)?
                }
            };
            rows.push(Row { bracket: b, offset });
        }
        Ok(Self { rows })
    }

    /// The brackets, ascending.
    pub fn brackets(&self) -> impl Iterator<Item = &Bracket> {
        self.rows.iter().map(|r| &r.bracket)
    }

    /// The symbol's max leverage: the first bracket's.
    pub fn max_leverage(&self) -> Leverage {
        self.rows
            .first()
            .map_or(Leverage(DEFAULT_MAX_LEVERAGE), |r| r.bracket.max_leverage)
    }

    fn row(&self, notional: Amount) -> Result<&Row, RiskError> {
        self.rows
            .iter()
            .find(|r| r.bracket.notional_cap.is_none_or(|cap| notional <= cap))
            .ok_or(RiskError::InvalidTiers)
    }

    /// The bracket a notional falls in.
    ///
    /// # Errors
    /// [`RiskError::InvalidTiers`] (unreachable for a validated table).
    pub fn bracket(&self, notional: Amount) -> Result<&Bracket, RiskError> {
        self.row(notional).map(|r| &r.bracket)
    }

    /// Maintenance margin of a notional (RSK-3, RSK-6): `⌈(notional × mmr_bps − offset) /
    /// 10 000⌉` of its bracket, continuous in the notional, rounded up.
    ///
    /// # Errors
    /// [`RiskError::Overflow`].
    pub fn maintenance_margin(&self, notional: Amount) -> Result<Amount, RiskError> {
        let row = self.row(notional)?;
        let scaled = notional
            .minor()
            .checked_mul(i128::from(row.bracket.mmr_bps))
            .and_then(|v| v.checked_sub(row.offset))
            .ok_or(RiskError::Overflow)?;
        Ok(Amount::from_minor(div_ceil(scaled.max(0), BPS)))
    }

    /// Refuses `leverage` above the max of the bracket `notional` falls in (RSK-6, RSK-10).
    ///
    /// # Errors
    /// [`RiskError::LeverageTooHigh`].
    pub fn check_leverage(&self, leverage: Leverage, notional: Amount) -> Result<(), RiskError> {
        if leverage > self.bracket(notional)?.max_leverage {
            return Err(RiskError::LeverageTooHigh);
        }
        Ok(())
    }
}

/// `⌈a / b⌉` for `a ≥ 0` and `b > 0`.
const fn div_ceil(a: i128, b: i128) -> i128 {
    let q = a / b;
    if a % b == 0 { q } else { q + 1 }
}

/// Initial margin of a notional at a leverage: `⌈notional / leverage⌉` (FUT-5, RSK-7).
pub fn initial_margin(notional: Amount, leverage: Leverage) -> Amount {
    Amount::from_minor(div_ceil(notional.minor().max(0), i128::from(leverage.0)))
}

/// Fee of `bps` on a notional, rounded up (EXC-11), the same rounding as matching's fee.
///
/// # Errors
/// [`RiskError::Overflow`].
pub fn fee_on(notional: Amount, bps: u32) -> Result<Amount, RiskError> {
    notional
        .minor()
        .max(0)
        .checked_mul(i128::from(bps))
        .map(|v| Amount::from_minor(div_ceil(v, BPS)))
        .ok_or(RiskError::Overflow)
}

/// Lots of an order of `lots` on `side` that would open or increase a position (RSK-5): all of
/// it when the position is flat or in the order's direction, else what is left once the
/// position is closed.
pub fn opening_lots(position: &Position, side: Side, lots: Lots) -> Lots {
    match position.direction() {
        Some(d) if d != Direction::of(side) => Lots(lots.0.saturating_sub(position.size().0)),
        _ => lots,
    }
}

/// What an order holds at placement (FUT-5, RSK-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderMargin {
    /// Lots the order would open (zero for a reduce-only order or a pure close).
    pub opening: Lots,
    /// Initial margin of the opening lots at the order price.
    pub initial: Amount,
    /// Taker fee on the whole order at the order price.
    pub fee: Amount,
}

impl OrderMargin {
    /// `initial + fee`, the amount held (LED-10).
    ///
    /// # Errors
    /// [`RiskError::Overflow`].
    pub fn total(self) -> Result<Amount, RiskError> {
        self.initial
            .checked_add(self.fee)
            .map_err(|_| RiskError::Overflow)
    }
}

/// One order's request for margin (FUT-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OrderRequest {
    /// Buy or sell.
    pub side: Side,
    /// The limit price, or for a market or stop-market order the worst price it may fill at
    /// (the slippage cap of SPT-2).
    pub price: Ticks,
    /// Lots.
    pub size: Lots,
    /// The member's leverage on the symbol.
    pub leverage: Leverage,
    /// The symbol's taker fee in bps.
    pub taker_fee_bps: u32,
    /// A reduce-only order opens nothing (FUT-4).
    pub reduce_only: bool,
}

/// The order margin to hold for `order` against the member's `position` (FUT-5, RSK-7).
///
/// # Errors
/// [`RiskError::ZeroSize`], [`RiskError::ZeroPrice`], [`RiskError::Overflow`].
pub fn order_margin(
    units: ContractUnits,
    position: &Position,
    order: &OrderRequest,
) -> Result<OrderMargin, RiskError> {
    if order.size.0 == 0 {
        return Err(RiskError::ZeroSize);
    }
    if order.price.0 == 0 {
        return Err(RiskError::ZeroPrice);
    }
    let opening = if order.reduce_only {
        Lots(0)
    } else {
        opening_lots(position, order.side, order.size)
    };
    Ok(OrderMargin {
        opening,
        initial: initial_margin(units.value(order.price, opening)?, order.leverage),
        fee: fee_on(units.value(order.price, order.size)?, order.taker_fee_bps)?,
    })
}

/// Admits an order (FUT-5, RSK-7): the position it would leave must stay within the leverage of
/// its bracket, and the free collateral must cover the order margin. Returns the margin to hold.
///
/// # Errors
/// [`RiskError::LeverageTooHigh`], [`RiskError::InsufficientMargin`], and as [`order_margin`].
pub fn check_order(
    tiers: &MarginTiers,
    units: ContractUnits,
    position: &Position,
    order: &OrderRequest,
    free_collateral: Amount,
) -> Result<OrderMargin, RiskError> {
    let margin = order_margin(units, position, order)?;
    if margin.opening.0 > 0 {
        let same = position.direction() == Some(Direction::of(order.side));
        let after = if same {
            position
                .size()
                .0
                .checked_add(margin.opening.0)
                .ok_or(RiskError::Overflow)?
        } else {
            margin.opening.0
        };
        tiers.check_leverage(order.leverage, units.value(order.price, Lots(after))?)?;
    }
    if margin.total()? > free_collateral {
        return Err(RiskError::InsufficientMargin);
    }
    Ok(margin)
}

/// Free collateral of the futures wallet (RSK-12): balance − order margins − position margins,
/// never below zero.
///
/// # Errors
/// [`RiskError::Overflow`].
pub fn free_collateral(
    balance: Amount,
    order_margins: Amount,
    position_margins: Amount,
) -> Result<Amount, RiskError> {
    let free = balance
        .minor()
        .checked_sub(order_margins.minor())
        .and_then(|v| v.checked_sub(position_margins.minor()))
        .ok_or(RiskError::Overflow)?;
    Ok(Amount::from_minor(free.max(0)))
}

/// The margin ratio of an isolated position (RSK-3): maintenance margin over equity, where equity
/// is the position margin plus the unrealized `PnL` at mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarginRatio {
    /// Maintenance margin at mark.
    pub maintenance: Amount,
    /// Position margin + unrealized `PnL` at mark.
    pub equity: Amount,
}

impl MarginRatio {
    /// True when the ratio is ≥ 1, or the equity is zero or negative (RSK-20).
    pub fn is_liquidatable(self) -> bool {
        self.equity.minor() <= 0 || self.maintenance >= self.equity
    }

    /// The ratio in bps rounded up, `None` when the equity is zero or negative (an infinite ratio).
    pub fn bps(self) -> Option<i128> {
        if self.equity.minor() <= 0 {
            return None;
        }
        self.maintenance
            .minor()
            .checked_mul(BPS)
            .map(|v| div_ceil(v, self.equity.minor()))
    }
}

/// An open position with its isolated margin and leverage (FUT-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Isolated {
    /// The position.
    pub position: Position,
    /// Margin held by the position, in settle minor units.
    pub margin: Amount,
    /// The member's leverage on the symbol.
    pub leverage: Leverage,
}

/// A leverage change (RSK-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeverageChange {
    /// The new leverage.
    pub leverage: Leverage,
    /// Margin to move from free collateral into the position (zero when raising the leverage or
    /// when the position already holds enough).
    pub margin_added: Amount,
}

impl Isolated {
    /// The margin ratio at `mark` (RSK-3).
    ///
    /// # Errors
    /// [`RiskError::ZeroPrice`], [`RiskError::Overflow`].
    pub fn margin_ratio(
        &self,
        tiers: &MarginTiers,
        units: ContractUnits,
        mark: Ticks,
    ) -> Result<MarginRatio, RiskError> {
        let upnl = self.position.unrealized_pnl(units, mark)?;
        let notional = self.position.notional(units, mark)?;
        Ok(MarginRatio {
            maintenance: tiers.maintenance_margin(notional)?,
            equity: self
                .margin
                .checked_add(upnl)
                .map_err(|_| RiskError::Overflow)?,
        })
    }

    /// Changes the leverage (RSK-10). The new leverage must not exceed the max of the bracket of
    /// the notional at `mark`, and the position must not be liquidatable at `mark`. Lowering the
    /// leverage tops the margin up to the initial margin of the entry value at the new leverage,
    /// from `free_collateral`; raising it leaves the margin as it is (take the excess with
    /// [`Isolated::remove_margin`]). A flat position only records the leverage.
    ///
    /// # Errors
    /// [`RiskError::LeverageTooHigh`], [`RiskError::InsufficientMargin`] (liquidatable, or the
    /// top-up exceeds the free collateral), [`RiskError::ZeroPrice`], [`RiskError::Overflow`];
    /// unchanged after an error.
    pub fn set_leverage(
        &mut self,
        tiers: &MarginTiers,
        units: ContractUnits,
        mark: Ticks,
        leverage: Leverage,
        free_collateral: Amount,
    ) -> Result<LeverageChange, RiskError> {
        tiers.check_leverage(leverage, self.position.notional(units, mark)?)?;
        if self.position.is_flat() {
            self.leverage = leverage;
            return Ok(LeverageChange {
                leverage,
                margin_added: Amount::ZERO,
            });
        }
        if self.margin_ratio(tiers, units, mark)?.is_liquidatable() {
            return Err(RiskError::InsufficientMargin);
        }
        let required = initial_margin(self.position.entry_value(), leverage);
        let margin_added = Amount::from_minor((required.minor() - self.margin.minor()).max(0));
        if margin_added > free_collateral {
            return Err(RiskError::InsufficientMargin);
        }
        self.margin = self
            .margin
            .checked_add(margin_added)
            .map_err(|_| RiskError::Overflow)?;
        self.leverage = leverage;
        Ok(LeverageChange {
            leverage,
            margin_added,
        })
    }

    /// Adds `amount` of free collateral to the position margin (RSK-10).
    ///
    /// # Errors
    /// [`RiskError::ZeroAmount`], [`RiskError::NoPosition`], [`RiskError::InsufficientMargin`]
    /// when `amount` exceeds `free_collateral`, [`RiskError::Overflow`].
    pub fn add_margin(&mut self, amount: Amount, free_collateral: Amount) -> Result<(), RiskError> {
        if amount.minor() <= 0 {
            return Err(RiskError::ZeroAmount);
        }
        if self.position.is_flat() {
            return Err(RiskError::NoPosition);
        }
        if amount > free_collateral {
            return Err(RiskError::InsufficientMargin);
        }
        self.margin = self
            .margin
            .checked_add(amount)
            .map_err(|_| RiskError::Overflow)?;
        Ok(())
    }

    /// The most margin [`Isolated::remove_margin`] takes back at `mark` (RSK-11): margin +
    /// min(unrealized `PnL`, 0) − initial margin of the notional at mark, never below zero. An
    /// unrealized profit is not released; what stays covers the initial margin, which is above the
    /// maintenance margin (RSK-6), so the ratio stays below 1.
    ///
    /// # Errors
    /// [`RiskError::ZeroPrice`], [`RiskError::Overflow`].
    pub fn removable_margin(&self, units: ContractUnits, mark: Ticks) -> Result<Amount, RiskError> {
        if self.position.is_flat() {
            return Ok(Amount::ZERO);
        }
        let loss = self.position.unrealized_pnl(units, mark)?.minor().min(0);
        let im = initial_margin(self.position.notional(units, mark)?, self.leverage);
        let removable = self
            .margin
            .minor()
            .checked_add(loss)
            .and_then(|v| v.checked_sub(im.minor()))
            .ok_or(RiskError::Overflow)?;
        Ok(Amount::from_minor(removable.max(0)))
    }

    /// Takes `amount` of the position margin back to free collateral (RSK-10, RSK-11).
    ///
    /// # Errors
    /// [`RiskError::ZeroAmount`], [`RiskError::NoPosition`], [`RiskError::InsufficientMargin`]
    /// above [`Isolated::removable_margin`], [`RiskError::ZeroPrice`], [`RiskError::Overflow`].
    pub fn remove_margin(
        &mut self,
        units: ContractUnits,
        mark: Ticks,
        amount: Amount,
    ) -> Result<(), RiskError> {
        if amount.minor() <= 0 {
            return Err(RiskError::ZeroAmount);
        }
        if self.position.is_flat() {
            return Err(RiskError::NoPosition);
        }
        if amount > self.removable_margin(units, mark)? {
            return Err(RiskError::InsufficientMargin);
        }
        self.margin = self
            .margin
            .checked_sub(amount)
            .map_err(|_| RiskError::Overflow)?;
        Ok(())
    }

    /// The liquidation price in ticks (RSK-13): for a long the highest tick at which the margin
    /// ratio is ≥ 1, for a short the lowest; `None` when flat or when a long cannot reach it above
    /// zero (margin ≥ entry value at 1×). Found by bisection on the exact integer predicate, so it
    /// agrees with [`MarginRatio::is_liquidatable`] tick for tick, brackets included.
    ///
    /// # Errors
    /// [`RiskError::Overflow`].
    pub fn liquidation_price(
        &self,
        tiers: &MarginTiers,
        units: ContractUnits,
    ) -> Result<Option<Ticks>, RiskError> {
        let Some(direction) = self.position.direction() else {
            return Ok(None);
        };
        let liquidatable = |t: u64| -> Result<bool, RiskError> {
            Ok(self.margin_ratio(tiers, units, Ticks(t))?.is_liquidatable())
        };
        match direction {
            Direction::Long => {
                if !liquidatable(1)? {
                    return Ok(None);
                }
                // Largest t with liquidatable(t): bankruptcy is liquidatable, and equity grows
                // faster than the maintenance margin as the price rises.
                let mut lo = 1_u64; // liquidatable
                let mut hi = self.bankruptcy_hint(units)?.saturating_mul(2).max(2);
                while liquidatable(hi)? {
                    if hi == u64::MAX {
                        return Ok(Some(Ticks(hi)));
                    }
                    lo = hi;
                    hi = hi.saturating_mul(2);
                }
                while hi - lo > 1 {
                    let mid = lo + (hi - lo) / 2;
                    if liquidatable(mid)? {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                Ok(Some(Ticks(lo)))
            }
            Direction::Short => {
                // Smallest t with liquidatable(t).
                let mut lo = 0_u64; // treated as not liquidatable
                let mut hi = self.bankruptcy_hint(units)?.max(1);
                while !liquidatable(hi)? {
                    if hi == u64::MAX {
                        return Ok(None);
                    }
                    lo = hi;
                    hi = hi.saturating_mul(2);
                }
                while hi - lo > 1 {
                    let mid = lo + (hi - lo) / 2;
                    if liquidatable(mid)? {
                        hi = mid;
                    } else {
                        lo = mid;
                    }
                }
                Ok(Some(Ticks(hi)))
            }
        }
    }

    /// The bankruptcy price in ticks (RSK-13), where the equity reaches zero: for a long
    /// `⌈(entry value − margin) / (size × quote_per_tick_lot)⌉`, for a short
    /// `⌊(entry value + margin) / (size × quote_per_tick_lot)⌋`, each rounded so a close at that
    /// price loses no more than the margin; `None` when flat or when a long's is at or below zero.
    ///
    /// # Errors
    /// [`RiskError::Overflow`].
    pub fn bankruptcy_price(&self, units: ContractUnits) -> Result<Option<Ticks>, RiskError> {
        let Some(direction) = self.position.direction() else {
            return Ok(None);
        };
        let per_tick = i128::from(self.position.size().0)
            .checked_mul(units.quote_per_tick_lot())
            .ok_or(RiskError::Overflow)?;
        let ev = self.position.entry_value().minor();
        let m = self.margin.minor();
        let ticks = match direction {
            Direction::Long => {
                let num = ev.checked_sub(m).ok_or(RiskError::Overflow)?;
                if num <= 0 {
                    return Ok(None);
                }
                div_ceil(num, per_tick)
            }
            Direction::Short => ev.checked_add(m).ok_or(RiskError::Overflow)? / per_tick,
        };
        if ticks <= 0 {
            return Ok(None);
        }
        u64::try_from(ticks)
            .map(|t| Some(Ticks(t)))
            .map_err(|_| RiskError::Overflow)
    }

    /// A starting tick for the liquidation search: the bankruptcy price, else 1.
    fn bankruptcy_hint(&self, units: ContractUnits) -> Result<u64, RiskError> {
        Ok(self.bankruptcy_price(units)?.map_or(1, |t| t.0))
    }
}
