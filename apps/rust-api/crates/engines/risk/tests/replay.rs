//! RSK-40 crash-replay of the risk engine (RSK-8, RSK-23, RSK-24, RSK-33, EXC-22): the same
//! index, book and fill inputs give the same marks, funding rates and liquidation commands, in the
//! same order with the same message ids, whether the engine runs straight through or crashes at
//! any step and restarts from what it records (the mark tick's basis EMA, the sampler's interval,
//! the liquidator's sequence and episodes) and the positions as stored.
//!
//! The scenario is a seeded walk: a few members hold isolated positions; the index and the book
//! move; each 250 ms step makes a mark; each whole minute samples the premium; every liquidation
//! order is filled for a seeded part of its size at its price (or the mark for a market close) and
//! then ends, as matching would answer it.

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

use oxb_engine_matching::{Command, OrderKind};
use oxb_engine_risk::{
    Amount, ContractUnits, Episode, FundingConfig, Isolated, Leverage, LiquidationConfig,
    LiquidationFill, Liquidator, Lots, MarginTiers, MarkConfig, MarkInput, MarkPrice, MarkPricer,
    MemberId, Position, PremiumSampler, PriceTick, Side, Ticks, TriggerBook, WorkingType, fee_on,
    settle_liquidation_fill,
};

const STEP_MS: i64 = 250;
const MINUTE_MS: i64 = 60_000;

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
}

/// What the market does at step `i`: index and book, fixed by the seed (the recorded inputs).
#[derive(Clone, Copy)]
struct Input {
    at_ms: i64,
    mark_in: MarkInput,
    /// Share of each liquidation order of this step that fills, in 1/4 (0..=4).
    fill_quarters: u64,
}

fn inputs(seed: u64, steps: usize, book_from: usize) -> Vec<Input> {
    let mut rng = Rng(seed | 1);
    let mut index: i64 = 500_000;
    (0..steps)
        .map(|i| {
            index += i64::try_from(rng.below(801)).unwrap() - 480; // drifts down
            let index_t = u64::try_from(index.max(1_000)).unwrap();
            let spread = 1 + rng.below(40);
            let skew = rng.below(600);
            let bid = index_t + skew;
            let has_book = i >= book_from && rng.below(5) != 0;
            Input {
                at_ms: i64::try_from(i + 1).unwrap() * STEP_MS,
                mark_in: MarkInput {
                    index: Ticks(index_t),
                    bid: has_book.then_some(Ticks(bid)),
                    ask: has_book.then_some(Ticks(bid + spread)),
                    last: (i >= book_from).then_some(Ticks(bid)),
                },
                fill_quarters: rng.below(5),
            }
        })
        .collect()
}

/// The engine state a crash loses and what a restart reads back.
#[derive(Clone)]
struct Engine {
    pricer: MarkPricer,
    sampler: PremiumSampler,
    liquidator: Liquidator,
    positions: BTreeMap<MemberId, Isolated>,
    fund: i128,
}

/// What the engine emits, compared between runs.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Out {
    Mark(i64, u64),
    Rate(i64, Option<i128>),
    Liquidation {
        msg: String,
        cancel: String,
        close: Command,
    },
}

fn units() -> ContractUnits {
    ContractUnits::new(100).unwrap()
}

fn tiers() -> MarginTiers {
    MarginTiers::single(Leverage::new(20).unwrap(), 50).unwrap()
}

fn start() -> Engine {
    let lev = Leverage::new(10).unwrap();
    let mut positions = BTreeMap::new();
    for (m, side, lots, margin_usdt) in [
        (1_u128, Side::Buy, 1_000_u64, 5_000_i128),
        (2, Side::Buy, 2_000, 6_000),
        (3, Side::Sell, 1_500, 4_000),
        (4, Side::Buy, 700, 3_000),
        (5, Side::Buy, 900, 2_500),
    ] {
        let mut p = Position::FLAT;
        p.apply_fill(units(), side, Ticks(500_000), Lots(lots))
            .unwrap();
        positions.insert(
            MemberId(m),
            Isolated {
                position: p,
                margin: Amount::from_minor(margin_usdt * 1_000_000),
                leverage: lev,
            },
        );
    }
    Engine {
        pricer: MarkPricer::new(MarkConfig::default()),
        sampler: PremiumSampler::new(
            FundingConfig::default(),
            FundingConfig::default().interval_ms(),
        )
        .unwrap(),
        liquidator: Liquidator::new(LiquidationConfig::default()),
        positions,
        fund: 0,
    }
}

/// One step: mark, premium sample, liquidation, and matching's answer to each liquidation order.
fn step(e: &mut Engine, seq: u64, input: Input, out: &mut Vec<Out>) -> MarkPrice {
    let m = e.pricer.step(input.at_ms, input.mark_in).unwrap();
    out.push(Out::Mark(input.at_ms, m.mark.0));
    if input.at_ms % MINUTE_MS == 0 {
        e.sampler.sample(input.at_ms, m.mark, m.index).unwrap();
        out.push(Out::Rate(input.at_ms, e.sampler.estimate().map(|r| r.0)));
    }
    let tick = PriceTick {
        source: WorkingType::Mark,
        price: m.mark,
        seq,
    };
    let liquidations = e
        .liquidator
        .on_mark(
            tick,
            &tiers(),
            units(),
            &e.positions,
            &mut TriggerBook::new(),
        )
        .unwrap();
    for l in liquidations {
        out.push(Out::Liquidation {
            msg: l.close_msg_id("BTCUSDTPERP"),
            cancel: l.cancel_msg_id("BTCUSDTPERP"),
            close: l.close,
        });
        let Command::Place(order) = l.close else {
            panic!("not a place")
        };
        let (price, lots) = match order.kind {
            OrderKind::Limit { price, size, .. } => (price, size),
            OrderKind::Market {
                amount: oxb_engine_matching::MarketAmount::Base(size),
            } => (m.mark, size),
            other => panic!("{other:?}"),
        };
        let filled = Lots(lots.0 * input.fill_quarters / 4);
        if filled.0 > 0 {
            let iso = e.positions[&l.member];
            let fee = fee_on(units().value(price, filled).unwrap(), 5).unwrap();
            let s = settle_liquidation_fill(
                &iso,
                units(),
                LiquidationFill {
                    price,
                    size: filled,
                    trading_fee: fee,
                },
                50,
                Amount::from_minor(e.fund),
            )
            .unwrap();
            e.fund += s.insurance_delta.minor();
            e.positions.insert(l.member, s.after);
        }
        assert!(e.liquidator.on_order_ended(l.order_id));
    }
    m
}

/// Restarts from what a crash leaves: the newest mark tick's EMA and time (RSK-8), the sampler
/// state of the open interval (rebuilt from the mark log after the newest funding event,
/// RSK-33), the liquidator's sequence and episodes, the stored positions and fund.
fn restart(e: &Engine, last_mark: &MarkPrice, last_ms: i64) -> Engine {
    Engine {
        pricer: MarkPricer::restore(
            MarkConfig::default(),
            Some(last_mark.basis_ema),
            Some(last_ms),
        ),
        sampler: PremiumSampler::restore(
            e.sampler.config(),
            e.sampler.next_funding_ms(),
            e.sampler.sum(),
            e.sampler.samples(),
            None,
        )
        .unwrap(),
        liquidator: Liquidator::restore(
            e.liquidator.config(),
            e.liquidator.next_seq(),
            e.liquidator
                .episodes()
                .collect::<Vec<(MemberId, Episode)>>(),
        ),
        positions: e.positions.clone(),
        fund: e.fund,
    }
}

fn straight(inputs: &[Input]) -> Vec<Out> {
    let mut e = start();
    let mut out = Vec::new();
    for (i, input) in inputs.iter().enumerate() {
        step(&mut e, u64::try_from(i).unwrap() + 1, *input, &mut out);
    }
    out
}

fn crashed_at(inputs: &[Input], crash: usize) -> Vec<Out> {
    let mut e = start();
    let mut out = Vec::new();
    let mut last = None;
    for (i, input) in inputs.iter().enumerate() {
        if i == crash {
            let (m, at) = last.expect("a mark before the crash");
            e = restart(&e, &m, at);
        }
        last = Some((
            step(&mut e, u64::try_from(i).unwrap() + 1, *input, &mut out),
            input.at_ms,
        ));
    }
    out
}

#[test]
fn the_same_inputs_give_the_same_marks_rates_and_liquidations() {
    for seed in 1..=20 {
        let inputs = inputs(seed, 1_200, 0);
        let a = straight(&inputs);
        assert!(
            a.iter().any(|o| matches!(o, Out::Liquidation { .. })),
            "seed {seed}: the walk liquidates someone"
        );
        assert_eq!(a, straight(&inputs), "seed {seed}: deterministic (RSK-23)");
    }
}

#[test]
fn a_crash_at_any_step_replays_to_the_same_commands() {
    for seed in 1..=6 {
        let inputs = inputs(seed, 800, 0);
        let want = straight(&inputs);
        for crash in (1..inputs.len()).step_by(37) {
            assert_eq!(
                crashed_at(&inputs, crash),
                want,
                "seed {seed}, crash at step {crash}"
            );
        }
    }
}

#[test]
fn a_crash_before_the_first_basis_sample_replays_to_the_same_marks() {
    // a new symbol: the index ticks before its book has a price (no sample, EMA not seeded); the
    // mark tick still records a basis EMA, and a restart restores the pricer from it (RSK-8)
    let inputs = inputs(3, 400, 20);
    let want = straight(&inputs);
    for crash in [5, 19] {
        let got = crashed_at(&inputs, crash);
        let first_diff = got.iter().zip(&want).position(|(g, w)| g != w);
        assert_eq!(
            first_diff,
            None,
            "crash at step {crash}: replay diverges at output {first_diff:?}: {:?} vs {:?}",
            first_diff.map(|i| &got[i]),
            first_diff.map(|i| &want[i])
        );
    }
}

#[test]
fn liquidation_message_ids_are_unique_and_follow_the_sequence() {
    let out = straight(&inputs(2, 1_200, 0));
    let mut seen = std::collections::BTreeSet::new();
    for o in &out {
        if let Out::Liquidation { msg, cancel, .. } = o {
            assert!(seen.insert(msg.clone()), "duplicate {msg}");
            assert_eq!(cancel, &format!("{msg}:cancel"));
        }
    }
}
