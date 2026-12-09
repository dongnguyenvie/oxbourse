---
title: "OXB-12.2 Feed driver: Gate public trades"
id: OXB-12.2
kind: phase
plan: OXB-12
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
specs: [MKD-1, MKD-7, MKD-27]
created: 2026-12-09
updated: 2026-12-09
order: 2
---

# OXB-12.2 Feed driver: Gate public trades

Plan: [OXB-12](./plan)

## Goal

A `gate` driver streams `spot.trades` of the configured USDT pairs as `Tick`s, behind feature `gate`.

## Spec

MKD-1, MKD-7, MKD-27; the source row of the feed-adapter table.

## Files owned

Base: `origin/master` (plan 5 brought the feeds registry; the plan branch carries it). Merge
`plan/oxb-12` into the phase branch before starting.

- Create: `apps/rust-api/crates/infra/feeds/src/gate.rs`,
  `apps/rust-api/crates/infra/feeds/fixtures/gate_trades.jsonl` (recorded messages for the contract
  tests of OXB-12.7).
- Modify, its own entries only (OXB-12.1..12.5 each add theirs next to the others; on a merge
  conflict keep every entry):
  - `apps/rust-api/crates/infra/feeds/src/lib.rs`: `#[cfg(feature = "gate")] pub mod gate;`
  - `apps/rust-api/crates/infra/feeds/src/registry.rs`: one registry entry, the `"gate"` name in
    `names()` and its `spawn` arm (`crate::gate::GateFeed::new(symbols)`), both under
    `#[cfg(feature = "gate")]`
  - `apps/rust-api/crates/infra/feeds/Cargo.toml`: one feature `gate = [...]` and `"gate"` added to
    `all`
  - the `INDEX_FEEDS` comment in `apps/rust-api/.env.example` only if it lists names (it does not
    today: leave it).

## Steps

1. Read `okx.rs` (closest shape: text ping, JSON trades) and `contract.rs`; copy the layout: `pub const URL`,
   `pub const SOURCE: &str = "gate"`, a `GateFeed` with `new(symbols)` and `with_url(url, symbols)`,
   `PriceFeed` (`connect` subscribes, `next_tick` drains a `VecDeque<Tick>`), a pure
   `decode(text) -> Result<Vec<Tick>>` for the tests, no API key (MKD-1).
2. Endpoint `wss://api.gateio.ws/ws/v4/`. Pair map `BTCUSDT` <-> `BTC_USDT`.
3. Subscribe: `{"time":<unix s>,"channel":"spot.trades","event":"subscribe","payload":["BTC_USDT","ETH_USDT"]}`;
   ack `{"channel":"spot.trades","event":"subscribe","result":{"status":"success"}}`; an `error`
   object logs once (MKD-7).
4. Data: `{"channel":"spot.trades","event":"update","result":{"id","create_time","create_time_ms","side","currency_pair","amount","price"}}`
   (one trade per frame; `price` a string; `create_time_ms` a string with a fractional part: take
   the integer ms).
5. Keepalive: send `{"time":<s>,"channel":"spot.ping"}` every 10 s; the `spot.pong` reply is
   ignored but counts as traffic.

## Acceptance

- [ ] Behind its feature; `cargo build -p oxb_infra_feeds --features gate` passes; no new crate besides the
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
