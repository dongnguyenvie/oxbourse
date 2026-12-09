//! Criterion benchmarks of the spot matcher (SPT-22) against the targets of EXC-27: at least
//! 200 k orders/s on one symbol and a p99 command-to-event latency of at most 1 ms in process.
//! A run below 80 % of a target exits non-zero, which is the bench gate of the plan.
//!
//! Run: `cargo bench -p oxb_engine_matching` (reference hardware: 8-core x86, one shard).

#![allow(missing_docs, clippy::cast_possible_truncation, clippy::similar_names)]

use std::hint::black_box;
use std::time::{Duration, Instant};

use criterion::{BatchSize, Criterion, Throughput};
use oxb_engine_matching::{
    Command, Lots, Matcher, MemberId, NewOrder, OrderId, OrderKind, Seq, Side, SymbolSpec, Ticks,
    TimeInForce,
};

/// EXC-27 throughput target, orders per second.
const TARGET_OPS: u128 = 200_000;
/// EXC-27 latency target, p99 command to event.
const TARGET_P99: Duration = Duration::from_millis(1);
/// A run below this share of a target fails the gate (EXC-27).
const GATE_PERCENT: u128 = 80;

const MID: u64 = 100_000;
const LEVELS: u64 = 200;
const RESTING_PER_SIDE: u64 = 5_000;
const MIX_LEN: usize = 20_000;

/// Deterministic xorshift, so every run feeds the same commands.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn matcher() -> Matcher {
    // A valid spec (both units above zero) cannot fail; the bench has nothing to fall back on.
    match Matcher::new(SymbolSpec::new(1_000, 10)) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("bench spec refused: {e}");
            std::process::exit(2);
        }
    }
}

fn limit(id: u64, member: u128, side: Side, price: u64, size: u64, tif: TimeInForce) -> Command {
    Command::Place(NewOrder {
        id: OrderId(id),
        member: MemberId(member),
        side,
        kind: OrderKind::Limit {
            price: Ticks(price),
            size: Lots(size),
            tif,
        },
        seq: Seq(id),
    })
}

/// A book with `RESTING_PER_SIDE` orders per side over `LEVELS` levels around `MID`; ids from 1.
fn seeded() -> Matcher {
    let mut m = matcher();
    let mut out = Vec::new();
    for i in 0..RESTING_PER_SIDE {
        let off = 1 + i % LEVELS;
        let member = u128::from(i % 500) + 1;
        let buy = limit(
            1 + 2 * i,
            member,
            Side::Buy,
            MID - off,
            10,
            TimeInForce::Gtc,
        );
        let sell = limit(
            2 + 2 * i,
            member,
            Side::Sell,
            MID + off,
            10,
            TimeInForce::Gtc,
        );
        m.execute(&buy, &mut out);
        m.execute(&sell, &mut out);
        out.clear();
    }
    m
}

const FIRST_NEW_ID: u64 = 2 * RESTING_PER_SIDE + 1;

/// Passive orders that rest and never cross.
fn place_resting(n: usize) -> Vec<Command> {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    (0..n as u64)
        .map(|i| {
            let r = rng.next();
            let off = 1 + r % LEVELS;
            let member = u128::from(1_000 + r % 500);
            if r & 1 == 0 {
                limit(
                    FIRST_NEW_ID + i,
                    member,
                    Side::Buy,
                    MID - off,
                    10,
                    TimeInForce::Gtc,
                )
            } else {
                limit(
                    FIRST_NEW_ID + i,
                    member,
                    Side::Sell,
                    MID + off,
                    10,
                    TimeInForce::Gtc,
                )
            }
        })
        .collect()
}

/// Cancels of the seeded orders, in a shuffled order.
fn cancels(n: usize) -> Vec<Command> {
    let mut rng = Rng(0xD1B5_4A32_D192_ED03);
    let mut ids: Vec<u64> = (1..=2 * RESTING_PER_SIDE).collect();
    for i in (1..ids.len()).rev() {
        let j = (rng.next() % (i as u64 + 1)) as usize;
        ids.swap(i, j);
    }
    ids.into_iter()
        .take(n)
        .map(|id| {
            let i = (id - 1) / 2;
            Command::Cancel {
                id: OrderId(id),
                member: MemberId(u128::from(i % 500) + 1),
            }
        })
        .collect()
}

/// Aggressive IOC orders from members that own no resting order: each fills against one or two
/// makers at the top of the book.
fn matching(n: usize) -> Vec<Command> {
    (0..n as u64)
        .map(|i| {
            let side = if i % 2 == 0 { Side::Buy } else { Side::Sell };
            let price = if i % 2 == 0 {
                MID + LEVELS
            } else {
                MID - LEVELS
            };
            limit(
                FIRST_NEW_ID + i,
                9_000_000,
                side,
                price,
                15,
                TimeInForce::Ioc,
            )
        })
        .collect()
}

/// A realistic mix: 50 % place, 30 % cancel, 20 % match.
fn mix(n: usize) -> Vec<Command> {
    let mut rng = Rng(0xA076_1D64_78BD_642F);
    let mut cancel_ids = (1..=2 * RESTING_PER_SIDE).rev();
    (0..n as u64)
        .map(|i| {
            let r = rng.next();
            let id = FIRST_NEW_ID + i;
            match r % 10 {
                0..=4 => {
                    let off = 1 + (r >> 8) % LEVELS;
                    let member = u128::from(1_000 + (r >> 20) % 500);
                    if r & 0x1000 == 0 {
                        limit(id, member, Side::Buy, MID - off, 10, TimeInForce::Gtc)
                    } else {
                        limit(id, member, Side::Sell, MID + off, 10, TimeInForce::Gtc)
                    }
                }
                5..=7 => match cancel_ids.next() {
                    Some(c) => Command::Cancel {
                        id: OrderId(c),
                        member: MemberId(u128::from((c - 1) / 2 % 500) + 1),
                    },
                    None => Command::CancelAll {
                        member: MemberId(1),
                    },
                },
                _ => {
                    let side = if r & 0x1000 == 0 {
                        Side::Buy
                    } else {
                        Side::Sell
                    };
                    let price = if side == Side::Buy {
                        MID + LEVELS
                    } else {
                        MID - LEVELS
                    };
                    limit(id, 9_000_000, side, price, 15, TimeInForce::Ioc)
                }
            }
        })
        .collect()
}

fn run(m: &mut Matcher, cmds: &[Command], out: &mut Vec<oxb_engine_matching::Event>) {
    for c in cmds {
        out.clear();
        m.execute(black_box(c), out);
        black_box(&*out);
    }
}

fn group(c: &mut Criterion, name: &str, cmds: &[Command]) {
    let mut g = c.benchmark_group(name);
    g.throughput(Throughput::Elements(cmds.len() as u64));
    g.bench_function("commands", |b| {
        b.iter_batched(
            || (seeded(), Vec::with_capacity(16)),
            |(mut m, mut out)| run(&mut m, cmds, &mut out),
            BatchSize::LargeInput,
        );
    });
    g.finish();
}

/// Times each command of the mix on its own and checks both EXC-27 targets at 80 %.
/// Returns false when the gate fails.
fn gate() -> bool {
    let cmds = mix(MIX_LEN);
    let mut m = seeded();
    let mut out = Vec::with_capacity(16);
    let mut lat = Vec::with_capacity(cmds.len());
    let start = Instant::now();
    for c in &cmds {
        out.clear();
        let t = Instant::now();
        m.execute(black_box(c), &mut out);
        black_box(&out);
        lat.push(t.elapsed());
    }
    let total = start.elapsed();
    lat.sort_unstable();
    let p99 = lat[(lat.len() * 99 / 100).min(lat.len() - 1)];
    let ops = cmds.len() as u128 * 1_000_000_000 / total.as_nanos().max(1);
    // Integer math only (floats are denied): the gate is 80 % of each target.
    let ops_ok = ops * 100 >= TARGET_OPS * GATE_PERCENT;
    // Latency: the target is the ceiling; a p99 above target / 0.8 fails.
    let p99_ok = p99.as_nanos() * GATE_PERCENT <= TARGET_P99.as_nanos() * 100;
    println!(
        "EXC-27 gate: {ops} orders/s (target {TARGET_OPS}, gate {}) {}; p99 {p99:?} \
         (target {TARGET_P99:?}) {}",
        TARGET_OPS * GATE_PERCENT / 100,
        if ops_ok { "ok" } else { "FAIL" },
        if p99_ok { "ok" } else { "FAIL" },
    );
    ops_ok && p99_ok
}

fn main() {
    let mut c = Criterion::default().configure_from_args();
    group(&mut c, "place_resting", &place_resting(MIX_LEN));
    group(&mut c, "cancel", &cancels(MIX_LEN / 2));
    group(&mut c, "match_ioc", &matching(MIX_LEN));
    group(&mut c, "mix_50_30_20", &mix(MIX_LEN));
    c.final_summary();
    if !gate() {
        std::process::exit(1);
    }
}
