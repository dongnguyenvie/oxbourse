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
    ladder_within(index, inventory, params, f, Decimal::ZERO, Decimal::ZERO)
}

/// [`ladder`] with `held_buy` and `held_sell` base already resting on each side (the ladder it
/// replaces, which may still fill until it is cancelled): each side's room is cut by them, so the
/// two ladders together stay inside the limit (PAP-13).
pub fn ladder_within(
    index: Decimal,
    inventory: Decimal,
    params: &Params,
    f: &Filters,
    held_buy: Decimal,
    held_sell: Decimal,
) -> Vec<Quote> {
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
    let mut buy_room = (params.max_inventory - inventory - held_buy).max(Decimal::ZERO);
    let mut sell_room = (params.max_inventory + inventory - held_sell).max(Decimal::ZERO);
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

    /// PAP-10: bids round down and asks up to the tick, sizes down to the step; a long bot
    /// quotes lower, a short one higher.
    #[test]
    fn the_ladder_rounds_to_the_filters_and_skews_with_the_inventory() {
        let d = |s: &str| s.parse::<Decimal>().unwrap();
        let params = Params {
            spread_bps: 10,
            level_step_bps: 10,
            levels: 2,
            size: d("1.23456"),
            max_inventory: d("10"),
            skew_bps: 100,
        };
        let filters = Filters {
            tick_size: d("0.5"),
            step_size: d("0.001"),
            min_notional: d("1"),
        };
        let flat = ladder(d("100"), Decimal::ZERO, &params, &filters);
        let prices = |quotes: &[Quote], side| -> Vec<Decimal> {
            quotes
                .iter()
                .filter(|q| q.side == side)
                .map(|q| q.price)
                .collect()
        };
        assert_eq!(prices(&flat, QuoteSide::Buy), [d("99.5"); 2]);
        assert_eq!(prices(&flat, QuoteSide::Sell), [d("100.5"); 2]);
        assert_eq!(quoted(&flat, QuoteSide::Buy), [d("1.234"); 2]);
        assert_eq!(flat[0].level, 0);
        let fine = Filters {
            tick_size: d("0.01"),
            ..filters
        };
        // half the limit shifts the mid by half the skew: 99.5 long, 100.5 short
        let long = ladder(d("100"), d("5"), &params, &fine);
        assert_eq!(prices(&long, QuoteSide::Buy)[0], d("99.40"));
        assert_eq!(prices(&long, QuoteSide::Sell)[0], d("99.60"));
        let short = ladder(d("100"), d("-5"), &params, &fine);
        assert_eq!(prices(&short, QuoteSide::Buy)[0], d("100.39"));
        assert_eq!(prices(&short, QuoteSide::Sell)[0], d("100.61"));
        // PAP-11: nothing without an index, a limit or a whole step; small levels are left out
        assert!(ladder(Decimal::ZERO, Decimal::ZERO, &params, &filters).is_empty());
        let none = Params {
            max_inventory: Decimal::ZERO,
            ..params.clone()
        };
        assert!(ladder(d("100"), Decimal::ZERO, &none, &filters).is_empty());
        let dust = Params {
            size: d("0.0001"),
            ..params.clone()
        };
        assert!(ladder(d("100"), Decimal::ZERO, &dust, &filters).is_empty());
        let high_floor = Filters {
            min_notional: d("1000"),
            ..filters
        };
        assert!(ladder(d("100"), Decimal::ZERO, &params, &high_floor).is_empty());
    }

    #[test]
    fn the_ladder_is_replaced_only_on_a_large_enough_move() {
        let d = |s: &str| s.parse::<Decimal>().unwrap();
        assert!(!moved(d("100"), d("100.01"), 2));
        assert!(moved(d("100"), d("100.02"), 2));
        assert!(moved(d("100"), d("99.98"), 2));
        assert!(moved(Decimal::ZERO, d("100"), 2), "nothing quoted yet");
    }
}
