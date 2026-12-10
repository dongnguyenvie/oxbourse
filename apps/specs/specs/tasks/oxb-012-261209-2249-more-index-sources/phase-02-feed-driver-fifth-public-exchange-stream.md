---
title: "OXB-12.2 Feed driver: fifth public exchange stream"
id: OXB-12.2
kind: phase
plan: OXB-12
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-12-2
blocked_by: []
specs: [MKD-1, MKD-7, MKD-27]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 0
---

# OXB-12.2 Feed driver: fifth public exchange stream

Plan: [OXB-12](./plan)

## Goal

A `source5` driver streams `spot.trades` of the configured USDT pairs as `Tick`s, behind feature `source5`.

## Spec

MKD-1, MKD-7, MKD-27; the source row of the feed-adapter table.

## Files owned

- Create: `apps/rust-api/crates/infra/feeds/src/source5.rs`,
  `apps/rust-api/crates/infra/feeds/fixtures/source5_trades.jsonl` (recorded messages for the contract
  tests of OXB-12.7).
- Modify, its own entries only (OXB-12.1..12.5 each add theirs next to the others; on a merge
  conflict keep every entry):
  - `apps/rust-api/crates/infra/feeds/src/lib.rs`: `#[cfg(feature = "source5")] pub mod source5;`
  - `apps/rust-api/crates/infra/feeds/src/registry.rs`: one registry entry, the `"source5"` name in
    `names()` and its `spawn` arm (`crate::source5::Source5Feed::new(symbols)`), both under
    `#[cfg(feature = "source5")]`
  - `apps/rust-api/crates/infra/feeds/Cargo.toml`: one feature `source5 = [...]` and `"source5"` added to
    `all`

## Steps

0. The plan branch is based on master after plan 5 (feeds registry `oxb_infra_feeds::registry`,
   feature `all`, `INDEX_FEEDS`); merge the plan branch into the phase branch first.
1. Read `source3.rs` (closest shape: text ping, JSON trades) and `contract.rs`; copy the layout: `pub const URL`,
   `pub const SOURCE: &str = "source5"`, a `Source5Feed` with `new(symbols)` and `with_url(url, symbols)`,
   `PriceFeed` (`connect` subscribes, `next_tick` drains a `VecDeque<Tick>`), a pure
   `decode(text) -> Result<Vec<Tick>>` for the tests, no API key (MKD-1).
2. Endpoint: the URL of the source's row in the feed-adapter table. Pair map `BTCUSDT` <-> `BTC_USDT`.
3. Subscribe: `{"time":<unix s>,"channel":"spot.trades","event":"subscribe","payload":["BTC_USDT","ETH_USDT"]}`;
   ack `{"channel":"spot.trades","event":"subscribe","result":{"status":"success"}}`; an `error`
   object logs once (MKD-7).
4. Data: `{"channel":"spot.trades","event":"update","result":{"id","create_time","create_time_ms","side","currency_pair","amount","price"}}`
   (one trade per frame; `price` a string; `create_time_ms` a string with a fractional part: take
   the integer ms).
5. Keepalive: send `{"time":<s>,"channel":"spot.ping"}` every 10 s; the `spot.pong` reply is
   ignored but counts as traffic.

## Acceptance

- [ ] Behind its feature; `cargo build -p oxb_infra_feeds --features source5` passes; no new crate besides the
      ones named in the steps (exact pins, ENG-534, version already in the lockfile when possible).
- [ ] Ticks carry the neutral symbol with its quote (`BTCUSDT`), prices parsed as `Decimal` from the
      text (never through `f64`), `ts_ms` from the exchange's trade time (MKD-7, MKD-27).
- [ ] The fixture holds the ack, at least three trades over two symbols, one keepalive frame and one
      unknown frame; the expected ticks are written in the Notes of OXB-12.7 by this worker.
- [ ] The source name appears only in this module, its fixture, its registry lines and the
      feed-adapter table of `market-data.md`.

## Gates

- [ ] `pnpm gates:rust`; no tests (OXB-12.7 writes them). Before done: `git merge plan/oxb-12`
      and run them again.

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 0m: source5 driver (spot.trades, 5s spot.ping), fixture source5_trades.jsonl; expected ticks: BTCUSDT 64000.10 @1700000001234, ETHUSDT 3200.55 @1700000002001, ETHUSDT 3200.60 @1700000003500; contract test lives in source5.rs
