---
title: "OXB-12.1 Feed driver: Kraken public trades"
id: OXB-12.1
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
order: 1
---

# OXB-12.1 Feed driver: Kraken public trades

Plan: [OXB-12](./plan)

## Goal

A `kraken` driver in `oxb_infra_feeds` streams public trades of the configured USDT pairs from the
WS v2 `trade` channel as `Tick`s, behind feature `kraken`.

## Spec

MKD-1 (driver, reconnect, heartbeat), MKD-7 (quote currency), MKD-27 (timestamps); the source row
of the feed-adapter table in `market-data.md`.

## Files owned

Base: `origin/master` (plan 5 brought the feeds registry; the plan branch carries it). Merge
`plan/oxb-12` into the phase branch before starting.

- Create: `apps/rust-api/crates/infra/feeds/src/kraken.rs`,
  `apps/rust-api/crates/infra/feeds/fixtures/kraken_trades.jsonl` (recorded messages for the contract
  tests of OXB-12.7).
- Modify, its own entries only (OXB-12.1..12.5 each add theirs next to the others; on a merge
  conflict keep every entry):
  - `apps/rust-api/crates/infra/feeds/src/lib.rs`: `#[cfg(feature = "kraken")] pub mod kraken;`
  - `apps/rust-api/crates/infra/feeds/src/registry.rs`: one registry entry, the `"kraken"` name in
    `names()` and its `spawn` arm (`crate::kraken::KrakenFeed::new(symbols)`), both under
    `#[cfg(feature = "kraken")]`
  - `apps/rust-api/crates/infra/feeds/Cargo.toml`: one feature `kraken = [...]` and `"kraken"` added to
    `all`
  - the `INDEX_FEEDS` comment in `apps/rust-api/.env.example` only if it lists names (it does not
    today: leave it).

## Steps

1. Read `okx.rs` (closest shape: text ping, JSON trades) and `contract.rs`; copy the layout: `pub const URL`,
   `pub const SOURCE: &str = "kraken"`, a `KrakenFeed` with `new(symbols)` and `with_url(url, symbols)`,
   `PriceFeed` (`connect` subscribes, `next_tick` drains a `VecDeque<Tick>`), a pure
   `decode(text) -> Result<Vec<Tick>>` for the tests, no API key (MKD-1).
2. Endpoint `wss://ws.kraken.com/v2`. Pair map `BTCUSDT` <-> `BTC/USDT` (quotes USDT, USDC, USD; base
   `BTC`, not the legacy `XBT`).
3. Subscribe once: `{"method":"subscribe","params":{"channel":"trade","symbol":["BTC/USDT","ETH/USDT"],"snapshot":false}}`;
   the ack is `{"method":"subscribe","success":true,"result":{...}}` per symbol; an ack with
   `success:false` (pair not listed) logs a warning once and is not a reconnect (MKD-7).
4. Data: `{"channel":"trade","type":"update","data":[{"symbol","side","price","qty","ord_type","trade_id","timestamp"}]}`;
   one tick per element; `price` is a JSON number, so deserialize it from the raw text
   (`serde_json` `arbitrary_precision` is not enabled: read the frame as `serde_json::value::RawValue`
   or parse the number token with `Decimal::from_str`); `timestamp` is RFC 3339 with microseconds:
   convert to ms without a new date crate if `time` is not already a dependency (split and parse).
5. Ignore `channel` `heartbeat` (sent each second, counts as traffic for the 10 s silence rule)
   and `status`; send `{"method":"ping"}` every 30 s (the server closes after 60 s without one).

## Acceptance

- [ ] Behind its feature; `cargo build -p oxb_infra_feeds --features kraken` passes; no new crate besides the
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
