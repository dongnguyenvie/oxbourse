---
title: "OXB-12.4 Feed driver: Crypto.com public trades"
id: OXB-12.4
kind: phase
plan: OXB-12
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-12-4
blocked_by: []
specs: [MKD-1, MKD-7, MKD-27]
created: 2026-12-09
updated: "2026-12-09"
order: 4
started: "2026-12-09"
finished: "2026-12-09"
minutes: 0
---

# OXB-12.4 Feed driver: Crypto.com public trades

Plan: [OXB-12](./plan)

## Goal

A `cryptocom` driver streams the `trade` channel of the configured USDT pairs as `Tick`s, behind
feature `cryptocom` (module and source name `cryptocom`).

## Spec

MKD-1, MKD-7, MKD-27; the source row of the feed-adapter table.

## Files owned

- Create: `apps/rust-api/crates/infra/feeds/src/cryptocom.rs`,
  `apps/rust-api/crates/infra/feeds/fixtures/cryptocom_trades.jsonl` (recorded messages for the contract
  tests of OXB-12.7).
- Modify, its own entries only (OXB-12.1..12.5 each add theirs next to the others; on a merge
  conflict keep every entry):
  - `apps/rust-api/crates/infra/feeds/src/lib.rs`: `#[cfg(feature = "cryptocom")] pub mod cryptocom;`
  - `apps/rust-api/crates/infra/feeds/src/registry.rs`: one registry entry, the `"cryptocom"` name in
    `names()` and its `spawn` arm (`crate::cryptocom::CryptocomFeed::new(symbols)`), both under
    `#[cfg(feature = "cryptocom")]`
  - `apps/rust-api/crates/infra/feeds/Cargo.toml`: one feature `cryptocom = [...]` and `"cryptocom"` added to
    `all`

## Steps

0. The plan branch is based on master after plan 5 (feeds registry `oxb_infra_feeds::registry`,
   feature `all`, `INDEX_FEEDS`); merge the plan branch into the phase branch first.
1. Read `okx.rs` (closest shape: text ping, JSON trades) and `contract.rs`; copy the layout: `pub const URL`,
   `pub const SOURCE: &str = "cryptocom"`, a `CryptocomFeed` with `new(symbols)` and `with_url(url, symbols)`,
   `PriceFeed` (`connect` subscribes, `next_tick` drains a `VecDeque<Tick>`), a pure
   `decode(text) -> Result<Vec<Tick>>` for the tests, no API key (MKD-1).
2. Endpoint `wss://stream.crypto.com/exchange/v1/market`. Wait 1 s after the socket opens before
   the first request (the server rate-limits requests sent right after connect). Pair map
   `BTCUSDT` <-> `BTC_USDT`.
3. Subscribe: `{"id":1,"method":"subscribe","params":{"channels":["trade.BTC_USDT","trade.ETH_USDT"]},"nonce":<ms>}`;
   the ack has `code:0`; a non-zero code logs once (MKD-7).
4. Data: `{"id":-1,"method":"subscribe","code":0,"result":{"channel":"trade","subscription":"trade.BTC_USDT","instrument_name":"BTC_USDT","data":[{"d","t","p","q","s","i"}]}}`;
   `p` price string, `t` trade time ms, `i` instrument; the first frame after subscribe may be a
   snapshot of recent trades: skip trades older than the connect time so a reconnect does not
   replay old prices into the index.
5. Heartbeat: the server sends `{"id":<n>,"method":"public/heartbeat"}` about every 30 s; answer
   `{"id":<n>,"method":"public/respond-heartbeat"}` at once or the server drops the connection.

## Acceptance

- [ ] Behind its feature; `cargo build -p oxb_infra_feeds --features cryptocom` passes; no new crate besides the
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
- 2026-12-09 in-progress → done (Dong Nguyen) in 0m: cryptocom driver, fixture and contract test (oxb_infra_feeds --all-features green); unsupported (non-USDT) symbols are skipped with a warning
