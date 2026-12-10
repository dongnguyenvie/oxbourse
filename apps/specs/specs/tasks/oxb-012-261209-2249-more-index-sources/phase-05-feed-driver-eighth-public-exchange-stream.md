---
title: "OXB-12.5 Feed driver: eighth public exchange stream"
id: OXB-12.5
kind: phase
plan: OXB-12
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-12-5
blocked_by: []
specs: [MKD-1, MKD-7, MKD-27]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
finished: "2026-12-09"
minutes: 12
---

# OXB-12.5 Feed driver: eighth public exchange stream

Plan: [OXB-12](./plan)

## Goal

A `source8` driver streams `market.<pair>.trade.detail` of the configured USDT pairs as `Tick`s,
behind feature `source8`; every frame is gzip-compressed.

## Spec

MKD-1, MKD-7, MKD-27; the source row of the feed-adapter table.

## Files owned

- Create: `apps/rust-api/crates/infra/feeds/src/source8.rs`,
  `apps/rust-api/crates/infra/feeds/fixtures/source8_trades.jsonl` (recorded messages for the contract
  tests of OXB-12.7).
- Modify, its own entries only (OXB-12.1..12.5 each add theirs next to the others; on a merge
  conflict keep every entry):
  - `apps/rust-api/crates/infra/feeds/src/lib.rs`: `#[cfg(feature = "source8")] pub mod source8;`
  - `apps/rust-api/crates/infra/feeds/src/registry.rs`: one registry entry, the `"source8"` name in
    `names()` and its `spawn` arm (`crate::source8::Source8Feed::new(symbols)`), both under
    `#[cfg(feature = "source8")]`
  - `apps/rust-api/crates/infra/feeds/Cargo.toml`: one feature `source8 = [...]` and `"source8"` added to
    `all`

## Steps

0. The plan branch is based on master after plan 5 (feeds registry `oxb_infra_feeds::registry`,
   feature `all`, `INDEX_FEEDS`); merge the plan branch into the phase branch first.
1. Read `source3.rs` (closest shape: text ping, JSON trades) and `contract.rs`; copy the layout: `pub const URL`,
   `pub const SOURCE: &str = "source8"`, a `Source8Feed` with `new(symbols)` and `with_url(url, symbols)`,
   `PriceFeed` (`connect` subscribes, `next_tick` drains a `VecDeque<Tick>`), a pure
   `decode(text) -> Result<Vec<Tick>>` for the tests, no API key (MKD-1).
2. Endpoint: the URL of the source's row in the feed-adapter table (its alternate host noted as a const, not
   used by default). Pair map `BTCUSDT` <-> `btcusdt` (lowercase, no separator).
3. Every server frame is a binary gzip of JSON: inflate with `flate2` (add it as an optional
   dependency of feature `source8`, exact pin; check the lockfile first). The fixture stores the
   decoded JSON text, one per line; `decode` takes the text, a `decode_binary` inflates then calls
   it, and the contract `Server` sends text, so the driver accepts both text and binary frames.
4. Subscribe one topic per pair: `{"sub":"market.btcusdt.trade.detail","id":"btcusdt"}`; ack
   `{"id":"btcusdt","status":"ok","subbed":"market.btcusdt.trade.detail","ts":...}`; `status:"error"`
   logs once (MKD-7).
5. Data: `{"ch":"market.btcusdt.trade.detail","ts":..,"tick":{"id":..,"ts":..,"data":[{"id","ts","tradeId","amount","price","direction"}]}}`;
   `price` is a JSON number: parse from the raw token, as in OXB-12.1 step 4; `ts` ms.
6. Heartbeat: the server sends `{"ping":<n>}` every 5 s; answer `{"pong":<n>}` within 5 s (two
   missed pings close the connection).

## Acceptance

- [ ] Behind its feature; `cargo build -p oxb_infra_feeds --features source8` passes; no new crate besides the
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
- 2026-12-09 in-progress → done (Dong Nguyen) in 12m: "source8
