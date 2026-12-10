//! The ladder of the bot (PAP-10): pure arithmetic from the index, the market filters and the
//! inventory, no IO.

use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;

const BPS: Decimal = Decimal::from_parts(10_000, 0, 0, false, 0);

/// Which side of the book a quote rests on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuoteSide {
    /// A bid.
    Buy,
    /// An ask.
    Sell,
}

/// One resting order the bot wants on the book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    /// Bid or ask.
    pub side: QuoteSide,
    /// Ladder level, 0 nearest the index.
    pub level: u32,
    /// Limit price, on the tick.
    pub price: Decimal,
    /// Base quantity, on the step.
    pub quantity: Decimal,
}

/// What the ladder depends on (PAP-10).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Params {
    /// Distance of level 0 from the (skewed) index, per side, in bps.
    pub spread_bps: u32,
    /// Extra distance between two levels, in bps.
    pub level_step_bps: u32,
    /// Number of levels per side.
    pub levels: u32,
    /// Base quantity per level.
    pub size: Decimal,
    /// Hard inventory limit per asset, base units (PAP-11): the bids add up to at most what is
    /// left up to it, the asks to at most what is left down to its negative (PAP-13).
    pub max_inventory: Decimal,
    /// Shift of the quoted mid, in bps, at the full inventory limit: a long bot quotes lower.
    pub skew_bps: u32,
}

/// The market filters the ladder rounds to (SPT-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filters {
    /// Price step.
    pub tick_size: Decimal,
    /// Quantity step.
    pub step_size: Decimal,
    /// Least `price × quantity`.
    pub min_notional: Decimal,
}

/// Rounds `value` down to a multiple of `step`.
fn floor_to(value: Decimal, step: Decimal) -> Decimal {
    if step <= Decimal::ZERO {
        return value;
    }
    (value / step).floor() * step
}

/// Rounds `value` up to a multiple of `step`.
fn ceil_to(value: Decimal, step: Decimal) -> Decimal {
    if step <= Decimal::ZERO {
        return value;
    }
    (value / step).ceil() * step
}

/// The quotes around `index` for a net `inventory` (base units, positive = long): bids rounded
/// down and asks rounded up to the tick, so a bid is always below every ask and the bot never
/// crosses itself (PAP-11, SPT-5). Each side adds up to at most the room left to the inventory
/// limit, nearest level first, so a side filled whole never passes it (PAP-13). A level under the
/// minimum notional or at zero quantity is left out.
pub fn ladder(index: Decimal, inventory: Decimal, params: &Params, f: &Filters) -> Vec<Quote> {
    let mut out = Vec::new();
    if index <= Decimal::ZERO || params.max_inventory <= Decimal::ZERO {
        return out;
    }
    let fill = (inventory / params.max_inventory).clamp(-Decimal::ONE, Decimal::ONE);
    let mid = index * (Decimal::ONE - fill * Decimal::from(params.skew_bps) / BPS);
    let qty = floor_to(params.size, f.step_size);
    if qty <= Decimal::ZERO {
        return out;
    }
    let mut buy_room = (params.max_inventory - inventory).max(Decimal::ZERO);
    let mut sell_room = (params.max_inventory + inventory).max(Decimal::ZERO);
    for level in 0..params.levels {
        let off = Decimal::from(params.spread_bps)
            + Decimal::from(level) * Decimal::from(params.level_step_bps);
        let off = off / BPS;
        let bid = floor_to(mid * (Decimal::ONE - off), f.tick_size);
        let size = floor_to(qty.min(buy_room), f.step_size);
        if push(&mut out, QuoteSide::Buy, level, bid, size, f) {
            buy_room -= size;
        }
        let ask = ceil_to(mid * (Decimal::ONE + off), f.tick_size);
        let size = floor_to(qty.min(sell_room), f.step_size);
        if push(&mut out, QuoteSide::Sell, level, ask, size, f) {
            sell_room -= size;
        }
    }
    out
}

fn push(
    out: &mut Vec<Quote>,
    side: QuoteSide,
    level: u32,
    price: Decimal,
    quantity: Decimal,
    f: &Filters,
) -> bool {
    let fits =
        price > Decimal::ZERO && quantity > Decimal::ZERO && price * quantity >= f.min_notional;
    if fits {
        out.push(Quote {
            side,
            level,
            price,
            quantity,
        });
    }
    fits
}

/// Whether `index` moved from `last` by at least `min_bps` (the bot refreshes on index change).
pub fn moved(last: Decimal, index: Decimal, min_bps: u32) -> bool {
    if last <= Decimal::ZERO {
        return true;
    }
    let bps = ((index - last).abs() / last * BPS)
        .to_u64()
        .unwrap_or(u64::MAX);
    bps >= u64::from(min_bps)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quoted(quotes: &[Quote], side: QuoteSide) -> Vec<Decimal> {
        quotes
            .iter()
            .filter(|q| q.side == side)
            .map(|q| q.quantity)
            .collect()
    }

    /// PAP-11: filling a whole side of the ladder never passes the inventory limit.
    #[test]
    fn each_side_is_capped_at_the_room_left() {
        let d = |s: &str| s.parse::<Decimal>().unwrap();
        let params = Params {
            spread_bps: 10,
            level_step_bps: 10,
            levels: 3,
            size: d("1"),
            max_inventory: d("2.5"),
            skew_bps: 0,
        };
        let filters = Filters {
            tick_size: d("0.01"),
            step_size: d("0.0001"),
            min_notional: d("1"),
        };
        let long = ladder(d("100"), d("1"), &params, &filters);
        assert_eq!(quoted(&long, QuoteSide::Buy), [d("1"), d("0.5")]);
        assert_eq!(quoted(&long, QuoteSide::Sell), [d("1"); 3]);
        let short = ladder(d("100"), d("-2.2"), &params, &filters);
        assert_eq!(quoted(&short, QuoteSide::Sell), [d("0.3")]);
        let full = ladder(d("100"), d("2.5"), &params, &filters);
        assert!(quoted(&full, QuoteSide::Buy).is_empty());
    }

    #[test]
    #[ignore = "test ticket: OXB-15.37: unit: ladder rounding, inventory limits and skew (PAP-10, PAP-11)"]
    fn ladder_rules() {}
}
