//! The sizing of a mirrored copy (CPY-11, CPY-21, CPY-26): what one lead fill asks of one copy
//! wallet. No IO and no clock: the same fill, controls and balances always give the same plan
//! (CPY-25). Sizes and prices are exact decimals as in futures; money is integer minor units.

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;

use super::copy_wallet::CopyMode;

/// The default of `COPY_MAX_SLIPPAGE_BPS` (config): a mirrored order is an IOC limit this far from
/// the lead's fill price, so it fills at market within the cap and the rest is cancelled (CPY-21).
/// A portfolio may set its own (`maxSlippageBps`, CPY-74).
pub const COPY_MAX_SLIPPAGE_BPS: u32 = 50;
/// The least slippage cap a portfolio or the config sets, bps (CPY-74).
pub const MIN_SLIPPAGE_BPS: u32 = 1;
/// The largest slippage cap a portfolio or the config sets, bps: 10 % (CPY-74).
pub const MAX_SLIPPAGE_BPS: u32 = 1_000;

/// Basis points in one.
const BPS: u32 = 10_000;

/// A side of a fill or an order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Buy,
    Sell,
}

impl Side {
    /// The stored and wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Buy => "buy",
            Self::Sell => "sell",
        }
    }

    /// The value of a stored string.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "buy" => Some(Self::Buy),
            "sell" => Some(Self::Sell),
            _ => None,
        }
    }

    /// The signed size of `quantity` on this side: a buy adds, a sell takes away.
    pub fn signed(self, quantity: Decimal) -> Decimal {
        match self {
            Self::Buy => quantity,
            Self::Sell => -quantity,
        }
    }
}

/// The filters of a perp symbol the sizing needs (FUT-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarketRules {
    pub tick_size: Decimal,
    pub step_size: Decimal,
    /// Least `price × quantity`, settle units.
    pub min_notional: Decimal,
    pub max_leverage: u32,
    pub taker_fee_bps: u32,
    /// Decimals of the settle asset's minor unit.
    pub settle_scale: u32,
}

/// One lead fill as the engine fanned it out (CPY-20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeadFill {
    pub side: Side,
    pub quantity: Decimal,
    pub price: Decimal,
    /// The lead's net position on the symbol before the fill, signed (CPY-26).
    pub position_before: Decimal,
    /// The lead account's futures balance at the fill, minor units (CPY-11).
    pub equity: i128,
    /// The lead's leverage on the symbol.
    pub leverage: u32,
    /// The slippage cap of the portfolio at the fill, bps (CPY-21, CPY-74).
    pub slippage_bps: u32,
}

/// The copy wallet at the time its copy is worked: its controls as they were at the fill's
/// sequence (CPY-15, CPY-25), its position on the symbol and its balance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Copier {
    pub mode: CopyMode,
    /// Minor units; present in `fixed_amount` mode.
    pub fixed_margin: Option<i64>,
    /// 0 follows the lead's.
    pub leverage: u32,
    pub take_profit_bps: u32,
    pub stop_loss_bps: u32,
    /// The copy position on the symbol, signed.
    pub position: Decimal,
    /// The copy wallet's balance (its funds and its futures account), minor units.
    pub equity: i128,
}

/// The opening part of a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Open {
    pub quantity: Decimal,
    pub leverage: u32,
    /// The IOC limit: the lead's price moved by the slippage cap against the copier.
    pub limit_price: Decimal,
    /// The margin and taker fee the order holds at its limit price, minor units, rounded up.
    pub margin: i128,
    pub take_profit_price: Option<Decimal>,
    pub stop_loss_price: Option<Decimal>,
}

/// The reducing part of a copy: a reduce-only IOC order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reduce {
    pub quantity: Decimal,
    pub limit_price: Decimal,
}

/// Why a part of a copy was not placed (CPY-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    /// The size rounded to the lot is zero or below the symbol's min notional.
    MinNotional,
    /// The lead's balance is not above zero, so a ratio cannot be taken.
    NoLeadEquity,
}

/// What a lead fill asks of a copy wallet, on the fill's side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plan {
    pub side: Side,
    pub reduce: Option<Reduce>,
    pub open: Result<Option<Open>, Skip>,
}

/// The part of a lead fill of `quantity` on `side` that reduces a position of `before` (signed),
/// and the part that opens or adds: a fill that crosses zero does both (CPY-26).
pub fn split(before: Decimal, side: Side, quantity: Decimal) -> (Decimal, Decimal) {
    let signed = side.signed(quantity);
    if before.is_zero() || before.is_sign_negative() == signed.is_sign_negative() {
        return (Decimal::ZERO, quantity);
    }
    let reduce = quantity.min(before.abs());
    (reduce, quantity - reduce)
}

/// `x` rounded down to a multiple of `step` (> 0).
pub fn floor_to(x: Decimal, step: Decimal) -> Option<Decimal> {
    x.checked_div(step)?.floor().checked_mul(step)
}

/// `x` rounded up to a multiple of `step` (> 0).
pub fn ceil_to(x: Decimal, step: Decimal) -> Option<Decimal> {
    x.checked_div(step)?.ceil().checked_mul(step)
}

fn bps(n: u32) -> Decimal {
    Decimal::from(n) / Decimal::from(BPS)
}

/// The IOC limit of an order on `side` at most `slippage_bps` worse than `price`, on the tick.
pub fn cap_price(side: Side, price: Decimal, slippage_bps: u32, tick: Decimal) -> Option<Decimal> {
    match side {
        Side::Buy => floor_to(price.checked_mul(Decimal::ONE + bps(slippage_bps))?, tick),
        Side::Sell => ceil_to(price.checked_mul(Decimal::ONE - bps(slippage_bps))?, tick),
    }
}

/// Minor units of `settle` units at `scale`, rounded up.
pub fn minor_ceil(settle: Decimal, scale: u32) -> Option<i128> {
    settle
        .checked_mul(Decimal::from(10_i64.checked_pow(scale)?))?
        .ceil()
        .to_i128()
}

/// Settle units of `minor` at `scale`.
pub fn settle_of(minor: i128, scale: u32) -> Option<Decimal> {
    Decimal::try_from_i128_with_scale(minor, scale).ok()
}

/// The leverage a copy opens at: the copier's override or the lead's, within the symbol's tier
/// (CPY-12, RSK-50).
pub fn leverage(copier: u32, lead: u32, max: u32) -> u32 {
    let wanted = if copier > 0 { copier } else { lead };
    wanted.clamp(1, max.max(1))
}

/// The TP/SL prices of a position opened on `side` at `entry` with `leverage`: `take_profit_bps`
/// and `stop_loss_bps` of the position's margin, so the price moves by bps ÷ leverage (CPY-13).
/// Each is rounded on the tick toward the entry; 0 is off, and a stop at or below zero is off.
pub fn tp_sl(
    side: Side,
    entry: Decimal,
    leverage: u32,
    take_profit_bps: u32,
    stop_loss_bps: u32,
    tick: Decimal,
) -> (Option<Decimal>, Option<Decimal>) {
    let lev = Decimal::from(leverage.max(1));
    let moved = |n: u32| bps(n).checked_div(lev);
    let tp = (take_profit_bps > 0)
        .then(|| moved(take_profit_bps))
        .flatten()
        .and_then(|m| match side {
            Side::Buy => floor_to(entry.checked_mul(Decimal::ONE + m)?, tick),
            Side::Sell => ceil_to(entry.checked_mul(Decimal::ONE - m)?, tick),
        })
        .filter(|p| p.is_sign_positive() && !p.is_zero() && *p != entry);
    let sl = (stop_loss_bps > 0)
        .then(|| moved(stop_loss_bps))
        .flatten()
        .and_then(|m| match side {
            Side::Buy => ceil_to(entry.checked_mul(Decimal::ONE - m)?, tick),
            Side::Sell => floor_to(entry.checked_mul(Decimal::ONE + m)?, tick),
        })
        .filter(|p| p.is_sign_positive() && !p.is_zero() && *p != entry);
    (tp, sl)
}

/// The copy's reduction: the copy position shrinks in the lead's proportion, and closes whole when
/// the lead's does (CPY-26). `None` when the copy holds nothing on the lead's side.
fn reduce(
    fill: &LeadFill,
    reduce: Decimal,
    copier: &Copier,
    rules: &MarketRules,
) -> Option<Reduce> {
    let before = fill.position_before;
    if reduce.is_zero()
        || copier.position.is_zero()
        || copier.position.is_sign_negative() != before.is_sign_negative()
    {
        return None;
    }
    let held = copier.position.abs();
    let quantity = if reduce >= before.abs() {
        held
    } else {
        floor_to(
            held.checked_mul(reduce)?.checked_div(before.abs())?,
            rules.step_size,
        )?
        .min(held)
    };
    if quantity.is_zero() {
        return None;
    }
    Some(Reduce {
        quantity,
        limit_price: cap_price(fill.side, fill.price, fill.slippage_bps, rules.tick_size)?,
    })
}

/// The copy's opening part (CPY-11, CPY-21): `fixed_ratio` takes the lead's size times the copy
/// wallet's balance over the lead's; `fixed_amount` puts the fixed margin at the leverage. The size
/// is rounded down to the lot; below the min notional it is skipped.
fn open(
    fill: &LeadFill,
    open: Decimal,
    copier: &Copier,
    rules: &MarketRules,
) -> Result<Option<Open>, Skip> {
    if open.is_zero() {
        return Ok(None);
    }
    let lev = leverage(copier.leverage, fill.leverage, rules.max_leverage);
    let raw = match (copier.mode, copier.fixed_margin) {
        (CopyMode::FixedAmount, Some(margin)) => settle_of(i128::from(margin), rules.settle_scale)
            .and_then(|m| m.checked_mul(Decimal::from(lev)))
            .and_then(|notional| notional.checked_div(fill.price)),
        _ => {
            if fill.equity <= 0 {
                return Err(Skip::NoLeadEquity);
            }
            let copy = Decimal::from_i128_with_scale(copier.equity.max(0), 0);
            let lead = Decimal::from_i128_with_scale(fill.equity, 0);
            open.checked_mul(copy).and_then(|x| x.checked_div(lead))
        }
    };
    let quantity = raw
        .and_then(|q| floor_to(q, rules.step_size))
        .unwrap_or(Decimal::ZERO);
    let notional = quantity.checked_mul(fill.price).unwrap_or(Decimal::ZERO);
    if quantity <= Decimal::ZERO || notional < rules.min_notional || notional.is_zero() {
        return Err(Skip::MinNotional);
    }
    let Some(limit_price) = cap_price(fill.side, fill.price, fill.slippage_bps, rules.tick_size)
    else {
        return Err(Skip::MinNotional);
    };
    let margin = quantity
        .checked_mul(limit_price)
        .and_then(|n| {
            let im = n.checked_div(Decimal::from(lev))?;
            let fee = n.checked_mul(bps(rules.taker_fee_bps))?;
            im.checked_add(fee)
        })
        .and_then(|m| minor_ceil(m, rules.settle_scale));
    let Some(margin) = margin else {
        return Err(Skip::MinNotional);
    };
    let (take_profit_price, stop_loss_price) = tp_sl(
        fill.side,
        fill.price,
        lev,
        copier.take_profit_bps,
        copier.stop_loss_bps,
        rules.tick_size,
    );
    Ok(Some(Open {
        quantity,
        leverage: lev,
        limit_price,
        margin,
        take_profit_price,
        stop_loss_price,
    }))
}

/// The plan of one lead fill for one copy wallet (CPY-11, CPY-21, CPY-26): the reduction first,
/// then the opening part.
pub fn plan(fill: &LeadFill, copier: &Copier, rules: &MarketRules) -> Plan {
    let (reducing, opening) = split(fill.position_before, fill.side, fill.quantity);
    Plan {
        side: fill.side,
        reduce: reduce(fill, reducing, copier, rules),
        open: open(fill, opening, copier, rules),
    }
}

/// Whether the max loss stop of a wallet is hit (CPY-13): its equity fell by at least
/// `max_loss_bps` of what was invested. 0 is off.
pub fn max_loss_hit(invested: i64, equity: i128, max_loss_bps: u32) -> bool {
    if max_loss_bps == 0 || invested <= 0 {
        return false;
    }
    let floor = i128::from(invested) * i128::from(BPS.saturating_sub(max_loss_bps.min(BPS)));
    equity.saturating_mul(i128::from(BPS)) <= floor
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: sizing per mode, lot rounding, min notional, reductions"]
    fn sizing() {}
}
