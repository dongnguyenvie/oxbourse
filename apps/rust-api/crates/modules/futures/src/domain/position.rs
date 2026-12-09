//! An isolated position as the futures module keeps it (FUT-2, RSK-4) and the ledger flows of one
//! fill on it (FUT-13). The position math itself (entry value, realized `PnL`, brackets, prices) is
//! `oxb_engine_risk`'s, reached through the [`crate::app::Risk`] port; what is here is integer
//! bookkeeping only (EXC-10, EXC-11).

use rust_decimal::Decimal;

use super::order::Side;

/// One member's position on one symbol (FUT-2): net size in lots (positive long, negative short),
/// entry value and isolated margin in settle minor units, the member's leverage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PositionState {
    pub size: i64,
    pub entry_value: i128,
    pub margin: i128,
    pub leverage: u32,
    /// Realized `PnL` over the position's life (display).
    pub realized_pnl: i128,
}

impl PositionState {
    /// A flat position at `leverage`.
    pub fn flat(leverage: u32) -> Self {
        Self {
            size: 0,
            entry_value: 0,
            margin: 0,
            leverage,
            realized_pnl: 0,
        }
    }

    /// The side that opens or adds to the position, `None` when flat.
    pub fn side(&self) -> Option<Side> {
        match self.size {
            0 => None,
            s if s > 0 => Some(Side::Buy),
            _ => Some(Side::Sell),
        }
    }

    /// Size in lots, unsigned.
    pub fn lots(&self) -> u64 {
        self.size.unsigned_abs()
    }
}

/// What the risk math needs of a market (FUT-1, RSK-6, v1 single bracket).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RiskSpec {
    pub quote_per_tick_lot: u128,
    pub max_leverage: u32,
    pub mmr_bps: u32,
    pub taker_fee_bps: u32,
}

/// An order's request for margin (FUT-5, RSK-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarginOrder {
    pub side: Side,
    /// The price the margin is held at: the limit price or the market order's slippage cap.
    pub ticks: u64,
    pub lots: u64,
    pub reduce_only: bool,
}

/// An admitted order (FUT-9): its size (a reduce-only order resized down to the position) and the
/// margin to hold (initial margin of the opening lots + taker fee, RSK-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Admission {
    pub lots: u64,
    pub hold: i128,
}

/// What one fill did to a position (RSK-4, RSK-5): lots closed and opened, the realized `PnL` of
/// the closed part, and the size and entry value after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FillEffect {
    pub closed: u64,
    pub opened: u64,
    pub realized_pnl: i128,
    pub size: i64,
    pub entry_value: i128,
}

/// A position's figures at a mark (RSK-2, RSK-3, RSK-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Figures {
    pub notional: i128,
    pub unrealized_pnl: i128,
    pub maintenance_margin: i128,
    /// Maintenance margin / equity in bps; `None` when equity ≤ 0.
    pub margin_ratio_bps: Option<i128>,
    pub liquidation_ticks: Option<u64>,
    pub bankruptcy_ticks: Option<u64>,
}

/// `⌈a / b⌉` for `a ≥ 0`, `b > 0`.
fn div_ceil(a: i128, b: i128) -> i128 {
    let q = a / b;
    if a % b == 0 { q } else { q + 1 }
}

/// Initial margin of `lots` at `ticks` and `leverage`: `⌈value / leverage⌉` (RSK-7); `None` on
/// overflow.
pub fn initial_margin(
    quote_per_tick_lot: u128,
    ticks: u64,
    lots: u64,
    leverage: u32,
) -> Option<i128> {
    let value = u128::from(ticks)
        .checked_mul(u128::from(lots))?
        .checked_mul(quote_per_tick_lot)?;
    Some(div_ceil(
        i128::try_from(value).ok()?,
        i128::from(leverage.max(1)),
    ))
}

/// The fee of `bps` on `value`, rounded up (EXC-11), as the risk engine's `fee_on`.
pub fn fee_on(value: u128, bps: u32) -> Option<i128> {
    let v = i128::try_from(value).ok()?.checked_mul(i128::from(bps))?;
    Some(div_ceil(v, 10_000))
}

/// The ledger flows of one member's side of a fill (FUT-13), all ≥ 0, in settle minor units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settlement {
    /// Taken from the order's hold into the position margin.
    pub take: i128,
    /// The trading fee paid out of the position margin.
    pub fee_paid: i128,
    /// The part of the fee the margin could not pay, paid by the insurance fund.
    pub fee_cover: i128,
    /// Margin released to available on a reduction.
    pub release: i128,
    /// Realized profit, from the symbol's `PnL` account to available.
    pub profit: i128,
    /// Realized loss paid out of the released margin.
    pub loss_from_release: i128,
    /// Realized loss paid out of the margin that stays.
    pub loss_from_margin: i128,
    /// Realized loss beyond the whole margin, paid by the insurance fund.
    pub loss_cover: i128,
    /// The position margin after the fill.
    pub margin_after: i128,
}

/// The flows of one fill side (FUT-13): the reduction releases the closed share of the margin
/// (`margin × closed / size`, floored; all of it on a full close or a flip), the realized loss is
/// paid from the release, then from the margin that stays, then by the insurance fund; the opening
/// lots take their initial margin `im_open` and the fee from the order's hold (at most what it has
/// left, `hold_left`); the fee is paid from the margin, any part it cannot pay by the fund. A
/// position left flat releases what margin remains.
pub fn settle_fill(
    before: &PositionState,
    effect: &FillEffect,
    im_open: i128,
    fee: i128,
    hold_left: i128,
) -> Settlement {
    let abs_before = i128::from(before.lots());
    let closed = i128::from(effect.closed);
    let mut release = if closed == 0 || abs_before == 0 {
        0
    } else if closed >= abs_before {
        before.margin
    } else {
        before.margin * closed / abs_before
    };
    let mut remaining = before.margin - release;
    let profit = effect.realized_pnl.max(0);
    let loss = (-effect.realized_pnl).max(0);
    let loss_from_release = loss.min(release);
    let rest = loss - loss_from_release;
    let loss_from_margin = rest.min(remaining);
    remaining -= loss_from_margin;
    let loss_cover = rest - loss_from_margin;
    let take = hold_left.min(im_open.saturating_add(fee)).max(0);
    let mut margin = remaining + take;
    let fee_paid = fee.min(margin).max(0);
    margin -= fee_paid;
    let fee_cover = fee - fee_paid;
    if effect.size == 0 && margin > 0 {
        release += margin;
        margin = 0;
    }
    Settlement {
        take,
        fee_paid,
        fee_cover,
        release,
        profit,
        loss_from_release,
        loss_from_margin,
        loss_cover,
        margin_after: margin,
    }
}

/// The entry price of a position: entry value / (size × units per tick), in ticks of `tick_size`.
pub fn entry_price(
    position: &PositionState,
    quote_per_tick_lot: u128,
    tick_size: Decimal,
) -> Option<Decimal> {
    if position.size == 0 {
        return None;
    }
    let denom =
        i128::from(position.lots()).checked_mul(i128::try_from(quote_per_tick_lot).ok()?)?;
    let ticks = Decimal::try_from_i128_with_scale(position.entry_value, 0)
        .ok()?
        .checked_div(Decimal::try_from_i128_with_scale(denom, 0).ok()?)?;
    Some(ticks.checked_mul(tick_size)?.round_dp(12).normalize())
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: fill settlement flows balance and margins (FUT-13, RSK-4)"]
    fn settle_fill_flows() {}
}
