//! Replay determinism of a shard (SPT-20, SPT-23..25, EXC-22, EXC-24): 1 M random command records
//! (opens, book commands on several symbols, unknown symbols, invalid specs and malformed bytes)
//! go through the codec into the reference [`Shard`]; snapshots are taken at random sequences. A
//! shard restored from each snapshot and fed the commands after it gives the same event record
//! bytes for every sequence and the same snapshot bytes at the end.
//!
//! `OXB_REPLAY_COMMANDS` overrides the count (default 1 000 000, SPT-20).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::many_single_char_names,
    missing_docs
)]

mod common;

use common::{Gen, LiveSet, Rng};
use oxb_engine_matching::codec::{
    decode_batch, decode_command, decode_snapshot, encode_batch, encode_command, encode_snapshot,
};
use oxb_engine_matching::{Outcome, Shard, ShardCommand, Symbol, SymbolSpec};

const SYMBOLS: [&str; 3] = ["BTCUSDT", "ETHUSDT", "SOLUSDT"];

fn spec_of(i: usize) -> SymbolSpec {
    let mut s = SymbolSpec::new(1 + i as u128 * 10, 1 + i as u128);
    s.maker_fee_bps = 10 - u32::try_from(i).unwrap();
    s.taker_fee_bps = 10 + u32::try_from(i).unwrap();
    s
}

/// The command record bytes of the run (index = seq − 1).
fn records(n: usize, seed: u64) -> Vec<Vec<u8>> {
    let mut rng = Rng::new(seed);
    let mut gens: Vec<Gen> = (0..SYMBOLS.len())
        .map(|i| Gen::new(seed ^ ((i as u64 + 1) * 0x1000_0001)))
        .collect();
    let mut live: Vec<LiveSet> = (0..SYMBOLS.len()).map(|_| LiveSet::default()).collect();
    // a scratch shard tells the generator which ids rest, so cancels hit real orders
    let mut scratch = Shard::new();
    let mut out = Vec::with_capacity(n);
    let mut opened = 0usize;
    for seq in 1..=n as u64 {
        let bytes = match rng.range(0, 999) {
            // the symbols open early, one by one; an open of an open symbol is AlreadyOpen
            _ if opened < SYMBOLS.len() && (seq == 1 || rng.chance(1)) => {
                let s = ShardCommand::Open {
                    symbol: Symbol::new(SYMBOLS[opened]).unwrap(),
                    spec: spec_of(opened),
                };
                opened += 1;
                encode_command(&s).unwrap()
            }
            0 => encode_command(&ShardCommand::Open {
                symbol: Symbol::new(SYMBOLS[0]).unwrap(),
                spec: SymbolSpec::new(5, 5),
            })
            .unwrap(),
            1 => {
                let mut bad = SymbolSpec::new(1, 1);
                bad.taker_fee_bps = 20_000;
                encode_command(&ShardCommand::Open {
                    symbol: Symbol::new("BADSPEC").unwrap(),
                    spec: bad,
                })
                .unwrap()
            }
            2 => {
                let cmd = gens[0].command(&[]);
                encode_command(&ShardCommand::Book {
                    symbol: Symbol::new("NOPE").unwrap(),
                    command: cmd,
                })
                .unwrap()
            }
            3 => vec![0xC1, 9, 9, 9],
            4 => vec![0xE1],
            _ => {
                let i = usize::try_from(rng.range(0, SYMBOLS.len() as u64 - 1)).unwrap();
                let cmd = gens[i].command(live[i].as_slice());
                encode_command(&ShardCommand::Book {
                    symbol: Symbol::new(SYMBOLS[i]).unwrap(),
                    command: cmd,
                })
                .unwrap()
            }
        };
        let decoded = decode_command(&bytes, seq).ok();
        let batch = scratch.apply(seq, 0, decoded.as_ref());
        if let (Some(sym), Outcome::Events(ev)) = (&batch.symbol, &batch.outcome)
            && let Some(i) = SYMBOLS.iter().position(|s| *s == sym.as_str())
        {
            live[i].track(ev);
        }
        out.push(bytes);
    }
    out
}

fn apply(shard: &mut Shard, seq: u64, bytes: &[u8]) -> Vec<u8> {
    let cmd = decode_command(bytes, seq).ok();
    let batch = shard.apply(seq, 0, cmd.as_ref());
    assert_eq!(batch.seq, seq);
    encode_batch(&batch).unwrap()
}

#[test]
fn restart_from_any_snapshot_replays_to_identical_events_and_books() {
    let n: usize = std::env::var("OXB_REPLAY_COMMANDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1_000_000);
    let cmds = records(n, 0x00C0_FFEE);

    // snapshot points: random sequences, plus the very start and the end
    let mut rng = Rng::new(7);
    let mut points: Vec<u64> = (0..12).map(|_| rng.range(1, n as u64)).collect();
    points.extend([0, n as u64]);
    points.sort_unstable();
    points.dedup();

    // reference run: every event record, and the snapshot bytes at each point
    let mut reference = Shard::new();
    let mut events: Vec<Vec<u8>> = Vec::with_capacity(n);
    let mut snaps: Vec<(u64, Vec<u8>)> = Vec::new();
    if points[0] == 0 {
        snaps.push((0, encode_snapshot(&reference.snapshot()).unwrap()));
    }
    let mut stats = [0usize; 6];
    for (i, bytes) in cmds.iter().enumerate() {
        let seq = i as u64 + 1;
        let rec = apply(&mut reference, seq, bytes);
        let b = decode_batch(&rec).unwrap();
        assert_eq!(
            encode_batch(&b).unwrap(),
            rec,
            "event record round trip at {seq}"
        );
        stats[match b.outcome {
            Outcome::Opened(_) => 0,
            Outcome::AlreadyOpen => 1,
            Outcome::InvalidSpec(_) => 2,
            Outcome::UnknownSymbol => 3,
            Outcome::Events(_) => 4,
            Outcome::Malformed => 5,
        }] += 1;
        events.push(rec);
        if points.binary_search(&seq).is_ok() {
            snaps.push((seq, encode_snapshot(&reference.snapshot()).unwrap()));
        }
    }
    assert!(
        stats.iter().all(|&c| c > 0) || n < 10_000,
        "every outcome reached: {stats:?}"
    );
    let final_snapshot = encode_snapshot(&reference.snapshot()).unwrap();
    let resting: usize = reference
        .snapshot()
        .books
        .iter()
        .map(|b| b.orders.len())
        .sum();
    eprintln!(
        "{n} commands, outcomes {stats:?}, {resting} orders resting, {} snapshots",
        snaps.len()
    );

    // restart from each snapshot and replay to the end
    for (at, bytes) in &snaps {
        let snap = decode_snapshot(bytes).unwrap();
        assert_eq!(snap.last_seq, *at);
        assert_eq!(
            &encode_snapshot(&snap).unwrap(),
            bytes,
            "snapshot round trip at {at}"
        );
        let mut shard = Shard::restore(&snap).unwrap();
        assert_eq!(shard.last_seq(), *at);
        assert_eq!(
            &encode_snapshot(&shard.snapshot()).unwrap(),
            bytes,
            "restored state = snapshot at {at}"
        );
        for seq in at + 1..=n as u64 {
            let idx = usize::try_from(seq - 1).unwrap();
            let rec = apply(&mut shard, seq, &cmds[idx]);
            assert!(
                rec == events[idx],
                "restart from {at}: event record {seq} differs"
            );
            if let Ok(k) = snaps.binary_search_by_key(&seq, |(s, _)| *s) {
                assert!(
                    encode_snapshot(&shard.snapshot()).unwrap() == snaps[k].1,
                    "restart from {at}: snapshot at {seq} differs"
                );
            }
        }
        assert!(
            encode_snapshot(&shard.snapshot()).unwrap() == final_snapshot,
            "restart from {at}: final book differs"
        );
    }
}

#[test]
fn place_takes_its_record_sequence_as_priority() {
    // SPT-23: whatever seq the writer put in a Place, the shard uses the record's
    let mut g = Gen::new(1);
    let mut shard = Shard::new();
    let sym = Symbol::new("BTCUSDT").unwrap();
    shard.apply(
        1,
        0,
        Some(&ShardCommand::Open {
            symbol: sym.clone(),
            spec: SymbolSpec::new(1, 1),
        }),
    );
    let mut seq = 2;
    while shard.book(&sym).unwrap().book().is_empty() {
        let mut cmd = g.command(&[]);
        if let oxb_engine_matching::Command::Place(ref mut o) = cmd {
            o.seq = oxb_engine_matching::Seq(999_999);
        }
        let bytes = encode_command(&ShardCommand::Book {
            symbol: sym.clone(),
            command: cmd,
        })
        .unwrap();
        apply(&mut shard, seq, &bytes);
        seq += 1;
    }
    let o = shard
        .book(&sym)
        .unwrap()
        .book()
        .orders()
        .next()
        .copied()
        .unwrap();
    assert_eq!(o.seq.0, seq - 1);
}

#[test]
fn malformed_and_misrouted_records_change_nothing() {
    let mut shard = Shard::new();
    let sym = Symbol::new("BTCUSDT").unwrap();
    let b = shard.apply(1, 0, None);
    assert_eq!((b.symbol, b.outcome), (None, Outcome::Malformed));
    let open = ShardCommand::Open {
        symbol: sym.clone(),
        spec: SymbolSpec::new(1, 1),
    };
    assert_eq!(
        shard.apply(2, 0, Some(&open)).outcome,
        Outcome::Opened(SymbolSpec::new(1, 1))
    );
    let again = ShardCommand::Open {
        symbol: sym.clone(),
        spec: SymbolSpec::new(2, 2),
    };
    assert_eq!(
        shard.apply(3, 0, Some(&again)).outcome,
        Outcome::AlreadyOpen
    );
    assert_eq!(
        *shard.book(&sym).unwrap().spec(),
        SymbolSpec::new(1, 1),
        "the first spec stays"
    );
    assert_eq!(shard.last_seq(), 3);
    // truncated and trailing bytes do not decode
    let mut bytes = encode_command(&open).unwrap();
    assert!(decode_command(&bytes[..bytes.len() - 1], 1).is_err());
    bytes.push(0);
    assert!(decode_command(&bytes, 1).is_err());
}
