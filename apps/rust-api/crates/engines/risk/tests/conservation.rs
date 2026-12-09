//! RSK-40 property tests: per symbol, Σ realized `PnL` + fees + funding + insurance flows = 0.
//!
//! Each case runs a seeded random life of one symbol: members trade with each other at a
//! wandering price (RSK-2, RSK-4, RSK-5), pay fees, pay and receive funding (RSK-31), and get
//! liquidated against a counterparty (RSK-25), then every position is closed. A model ledger holds
//! one cash account per member and the symbol's `pnl`, `fees` and `insurance` accounts; every flow
//! the engine computes moves money between them. At the end:
//!
//! - the `pnl` account is exactly zero: the realized `PnL` of all members sums to zero once the
//!   symbol is flat (RSK-4);
//! - the accounts sum to what the members brought (every flow balances, LED-3);
//! - `fees` holds exactly the fees charged and `insurance` exactly the funding residuals plus the
//!   liquidation flows (RSK-26, RSK-31);
//! - every liquidation fill and funding time balances on its own.
//!
//! The generator is a fixed xorshift, so a failing seed replays (no new dependency).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::many_single_char_names,
    clippy::uninlined_format_args,
    clippy::assert_is_empty,
    clippy::match_wildcard_for_single_variants
)]

use std::collections::BTreeMap;

use oxb_engine_matching::{Asset, Fee, OrderId, Trade};
use oxb_engine_risk::{
    Amount, ContractUnits, FundingRate, Isolated, Leverage, LiqAccount, LiquidationFill, Lots,
    MemberId, Position, PositionBook, Side, Ticks, fee_on, funding_payments, funding_residual,
    settle_liquidation_fill,
};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        let span = u64::try_from(hi - lo + 1).unwrap();
        lo + i64::try_from(self.below(span)).unwrap()
    }
}

/// The model ledger of one symbol.
#[derive(Default)]
struct Books {
    cash: BTreeMap<MemberId, i128>,
    pnl: i128,
    fees: i128,
    insurance: i128,
    /// What the flows say the fees and the fund should hold.
    fees_charged: i128,
    insurance_flows: i128,
    realized: i128,
}

impl Books {
    fn total(&self) -> i128 {
        self.cash.values().sum::<i128>() + self.pnl + self.fees + self.insurance
    }

    fn cash(&mut self, m: MemberId) -> &mut i128 {
        self.cash.entry(m).or_insert(0)
    }
}

const MEMBERS: u128 = 6;
const FEE_BPS: u32 = 5;
const LIQ_FEE_BPS: u32 = 50;

fn trade(taker: MemberId, maker: MemberId, side: Side, price: Ticks, size: Lots) -> Trade {
    Trade {
        maker_order: OrderId(1),
        maker_member: maker,
        taker_order: OrderId(2),
        taker_member: taker,
        taker_side: side,
        price,
        size,
        base: 0,
        quote: 0,
        maker_fee: Fee {
            asset: Asset::Quote,
            amount: 0,
        },
        taker_fee: Fee {
            asset: Asset::Quote,
            amount: 0,
        },
    }
}

/// One fill between two members, each side's realized `PnL` against `pnl` and its fee to `fees`.
fn settle_trade(book: &mut PositionBook, books: &mut Books, t: &Trade) {
    let units = book.units();
    for change in book.apply_trade(t).unwrap() {
        let r = change.effect.realized_pnl.minor();
        *books.cash(change.member) += r;
        books.pnl -= r;
        books.realized += r;
        let fee = fee_on(units.value(t.price, t.size).unwrap(), FEE_BPS)
            .unwrap()
            .minor();
        *books.cash(change.member) -= fee;
        books.fees += fee;
        books.fees_charged += fee;
    }
}

/// A funding time at `mark` and `rate` over every open position; each member's margin is drawn
/// from its cash so a payer can be short of it.
fn fund(book: &PositionBook, books: &mut Books, rng: &mut Rng, mark: Ticks, rate: i128) {
    let lev = Leverage::new(10).unwrap();
    let positions: Vec<(MemberId, Isolated)> = book
        .iter()
        .map(|(m, p)| {
            let margin = i128::from(rng.below(3)) * p.entry_value().minor() / 1_000;
            (
                m,
                Isolated {
                    position: p,
                    margin: Amount::from_minor(margin),
                    leverage: lev,
                },
            )
        })
        .collect();
    let payments =
        funding_payments(book.units(), mark, FundingRate(rate), positions.clone()).unwrap();
    // a payer with no margin pays nothing and is left out of the payments: capped too
    let payer = FundingRate(rate).payer();
    let mut capped = positions.iter().any(|(m, iso)| {
        iso.position.direction() == payer && !payments.iter().any(|p| p.member == *m)
    });
    for p in &payments {
        let iso = positions.iter().find(|(m, _)| *m == p.member).unwrap().1;
        assert!(p.amount.minor() != 0);
        if p.amount.minor() < 0 {
            assert!(
                -p.amount.minor() <= iso.margin.minor(),
                "a payer pays at most its margin"
            );
            capped |= -p.amount.minor() < p.due.minor();
        } else {
            assert_eq!(p.amount, p.due, "a receiver gets ⌊notional × |rate|⌋");
        }
        *books.cash(p.member) += p.amount.minor();
    }
    let residual = funding_residual(&payments).unwrap().minor();
    let sum: i128 = payments.iter().map(|p| p.amount.minor()).sum();
    assert_eq!(sum + residual, 0, "a funding time balances with the fund");
    if !capped {
        // open interest is balanced, so the payers' ⌈⌉ covers the receivers' ⌊⌋
        assert!(
            residual >= 0,
            "the fund keeps the rounding, never pays it: {residual}"
        );
        assert!(residual <= i128::try_from(payments.len()).unwrap());
    }
    books.insurance += residual;
    books.insurance_flows += residual;
}

/// A liquidation fill: `victim` closes `lots` of its position against `counter`, which takes the
/// other side as an ordinary fill. The victim's postings move between its cash (the position
/// margin), `pnl` (the counterparties of its realized `PnL`), `fees` and `insurance`.
fn liquidate(
    book: &mut PositionBook,
    books: &mut Books,
    rng: &mut Rng,
    victim: MemberId,
    counter: MemberId,
    price: Ticks,
) {
    let units = book.units();
    let position = book.position(victim);
    let Some(direction) = position.direction() else {
        return;
    };
    let lots = Lots(1 + rng.below(position.size().0));
    let margin = i128::from(rng.below(4)) * position.entry_value().minor() / 100;
    let isolated = Isolated {
        position,
        margin: Amount::from_minor(margin),
        leverage: Leverage::new(10).unwrap(),
    };
    let fee = fee_on(units.value(price, lots).unwrap(), FEE_BPS).unwrap();
    let s = settle_liquidation_fill(
        &isolated,
        units,
        LiquidationFill {
            price,
            size: lots,
            trading_fee: fee,
        },
        LIQ_FEE_BPS,
        Amount::from_minor(books.insurance),
    )
    .unwrap();
    let net = |a| s.net(a).minor();
    assert_eq!(
        net(LiqAccount::PositionMargin)
            + net(LiqAccount::Counterparty)
            + net(LiqAccount::Fees)
            + net(LiqAccount::Insurance),
        0
    );
    assert_eq!(net(LiqAccount::Counterparty), -s.realized_pnl.minor());
    assert_eq!(net(LiqAccount::Fees), fee.minor());
    assert_eq!(net(LiqAccount::Insurance), s.insurance_delta.minor());
    assert_eq!(
        s.after.margin.minor(),
        margin + net(LiqAccount::PositionMargin)
    );
    if s.is_shortfall() {
        assert!(books.insurance + s.insurance_delta.minor() < 0);
    }
    // the margin is part of the victim's cash; what the fill leaves stays in it
    *books.cash(victim) += net(LiqAccount::PositionMargin);
    books.pnl += net(LiqAccount::Counterparty);
    books.fees += net(LiqAccount::Fees);
    books.fees_charged += fee.minor();
    books.insurance += net(LiqAccount::Insurance);
    books.insurance_flows += net(LiqAccount::Insurance);
    books.realized += s.realized_pnl.minor();

    // the counterparty takes the opposite fill as an ordinary trade side
    let change = book
        .apply_fill(counter, direction.closing_side().opposite(), price, lots)
        .unwrap();
    let r = change.effect.realized_pnl.minor();
    *books.cash(counter) += r;
    books.pnl -= r;
    books.realized += r;
    let cfee = fee_on(units.value(price, lots).unwrap(), FEE_BPS)
        .unwrap()
        .minor();
    *books.cash(counter) -= cfee;
    books.fees += cfee;
    books.fees_charged += cfee;

    // the victim's position as the settlement left it
    assert_eq!(s.after.position.size().0, position.size().0 - lots.0);
    book.restore(victim, s.after.position);
}

/// Closes every position: longs sell to shorts at `price` until the symbol is flat.
fn flatten(book: &mut PositionBook, books: &mut Books, price: Ticks) {
    loop {
        let open: Vec<(MemberId, Position)> = book.iter().collect();
        let long = open
            .iter()
            .find(|(_, p)| p.direction() == Some(oxb_engine_risk::Direction::Long));
        let short = open
            .iter()
            .find(|(_, p)| p.direction() == Some(oxb_engine_risk::Direction::Short));
        match (long, short) {
            (Some((l, lp)), Some((s, sp))) => {
                let size = Lots(lp.size().0.min(sp.size().0));
                settle_trade(book, books, &trade(*l, *s, Side::Sell, price, size));
            }
            (None, None) => return,
            other => panic!("open interest unbalanced: {other:?}"),
        }
    }
}

fn run_case(seed: u64, steps: usize) {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let units = ContractUnits::new(u128::from(1 + rng.below(250))).unwrap();
    let mut book = PositionBook::new(units);
    let mut books = Books::default();
    for m in 0..MEMBERS {
        *books.cash(MemberId(m)) = 1_000_000_000;
    }
    books.insurance = i128::from(rng.below(2)) * 50_000_000;
    let start = books.total();
    let (fees0, insurance0) = (books.fees, books.insurance);
    let mut price: i64 = 10_000;
    for _ in 0..steps {
        price = (price + rng.range(-150, 150)).max(1);
        let p = Ticks(u64::try_from(price).unwrap());
        let a = MemberId(u128::from(rng.below(6)));
        let b = MemberId((a.0 + 1 + u128::from(rng.below(5))) % MEMBERS);
        match rng.below(20) {
            0 => {
                let rate = i128::from(rng.range(-750_000, 750_000));
                fund(&book, &mut books, &mut rng, p, rate);
            }
            1 | 2 => liquidate(&mut book, &mut books, &mut rng, a, b, p),
            _ => {
                let side = if rng.below(2) == 0 {
                    Side::Buy
                } else {
                    Side::Sell
                };
                let size = Lots(1 + rng.below(40));
                settle_trade(&mut book, &mut books, &trade(a, b, side, p, size));
            }
        }
        assert_eq!(books.total(), start, "seed {seed}: every flow balances");
        assert_eq!(
            books.pnl, -books.realized,
            "seed {seed}: pnl holds −Σ realized"
        );
    }
    flatten(&mut book, &mut books, Ticks(u64::try_from(price).unwrap()));
    assert!(book.is_empty());
    assert_eq!(
        books.realized, 0,
        "seed {seed}: Σ realized PnL is zero once flat (RSK-4)"
    );
    assert_eq!(
        books.pnl, 0,
        "seed {seed}: the pnl account is empty once flat"
    );
    assert_eq!(books.fees - fees0, books.fees_charged, "seed {seed}: fees");
    assert_eq!(
        books.insurance - insurance0,
        books.insurance_flows,
        "seed {seed}: insurance"
    );
    // Σ member cash changes + fees + insurance changes = 0 (realized is zero)
    let members: i128 =
        books.cash.values().sum::<i128>() - 1_000_000_000 * i128::try_from(MEMBERS).unwrap();
    assert_eq!(
        members + (books.fees - fees0) + (books.insurance - insurance0),
        0,
        "seed {seed}"
    );
}

#[test]
fn realized_fees_funding_and_insurance_sum_to_zero_per_symbol() {
    for seed in 1..=300 {
        run_case(seed, 400);
    }
}

#[test]
fn realized_pnl_of_a_symbol_sums_to_zero_with_rounding_units() {
    // units of 1 minor unit per tick-lot make every partial reduction round (RSK-4)
    for seed in 1..=200 {
        let mut rng = Rng(seed | 1);
        let mut book = PositionBook::new(ContractUnits::new(1).unwrap());
        let mut books = Books::default();
        let mut price: i64 = 997;
        for _ in 0..300 {
            price = (price + rng.range(-9, 9)).max(1);
            let a = MemberId(u128::from(rng.below(4)));
            let b = MemberId((a.0 + 1 + u128::from(rng.below(3))) % 4);
            let side = if rng.below(2) == 0 {
                Side::Buy
            } else {
                Side::Sell
            };
            let t = trade(
                a,
                b,
                side,
                Ticks(u64::try_from(price).unwrap()),
                Lots(1 + rng.below(7)),
            );
            settle_trade(&mut book, &mut books, &t);
        }
        flatten(&mut book, &mut books, Ticks(u64::try_from(price).unwrap()));
        assert_eq!(books.realized, 0, "seed {seed}");
    }
}
