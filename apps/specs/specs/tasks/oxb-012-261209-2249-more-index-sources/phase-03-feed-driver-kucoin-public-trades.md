---
title: "OXB-12.3 Feed driver: KuCoin public trades"
id: OXB-12.3
kind: phase
plan: OXB-12
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-12-3
blocked_by: []
specs: [MKD-1, MKD-7, MKD-27]
created: 2026-12-09
updated: "2026-12-09"
order: 3
started: "2026-12-09"
finished: "2026-12-09"
minutes: 1
---

# OXB-12.3 Feed driver: KuCoin public trades

Plan: [OXB-12](./plan)

## Goal

A `kucoin` driver streams `/market/match` of the configured USDT pairs as `Tick`s, behind feature
`kucoin`; it takes the public connect token over REST on every connect (no API key).

## Spec

MKD-1, MKD-7, MKD-27; the source row of the feed-adapter table.

## Files owned

- Create: `apps/rust-api/crates/infra/feeds/src/kucoin.rs`,
  `apps/rust-api/crates/infra/feeds/fixtures/kucoin_trades.jsonl` (recorded messages for the contract
  tests of OXB-12.7).
- Modify, its own entries only (OXB-12.1..12.5 each add theirs next to the others; on a merge
  conflict keep every entry):
  - `apps/rust-api/crates/infra/feeds/src/lib.rs`: `#[cfg(feature = "kucoin")] pub mod kucoin;`
  - `apps/rust-api/crates/infra/feeds/src/registry.rs`: one registry entry, the `"kucoin"` name in
    `names()` and its `spawn` arm (`crate::kucoin::KucoinFeed::new(symbols)`), both under
    `#[cfg(feature = "kucoin")]`
  - `apps/rust-api/crates/infra/feeds/Cargo.toml`: one feature `kucoin = [...]` and `"kucoin"` added to
    `all`

## Steps

0. The plan branch is based on master after plan 5 (feeds registry `oxb_infra_feeds::registry`,
   feature `all`, `INDEX_FEEDS`); merge the plan branch into the phase branch first.
1. Read `okx.rs` (closest shape: text ping, JSON trades) and `contract.rs`; copy the layout: `pub const URL`,
   `pub const SOURCE: &str = "kucoin"`, a `KucoinFeed` with `new(symbols)` and `with_url(url, symbols)`,
   `PriceFeed` (`connect` subscribes, `next_tick` drains a `VecDeque<Tick>`), a pure
   `decode(text) -> Result<Vec<Tick>>` for the tests, no API key (MKD-1).
2. `connect`: `POST https://api.kucoin.com/api/v1/bullet-public` (empty body, no key) answers
   `{code:"200000",data:{token,instanceServers:[{endpoint,pingInterval,pingTimeout,...}]}}`. Use the
   HTTP client already in the workspace (`reqwest`, rustls) only if it is there; otherwise do the
   one POST with `tokio` + `tokio-rustls` the WebSocket already pulls in, or ask the coordinator
   (do not add an HTTP crate unasked). `with_url` takes the REST base too, so tests point both at
   a local server.
3. Connect `<endpoint>?token=<token>&connectId=<random>`; wait for `{"type":"welcome"}`; subscribe
   `{"id":"<n>","type":"subscribe","topic":"/market/match:BTC-USDT,ETH-USDT","privateChannel":false,"response":true}`
   (up to 100 symbols per topic), ack `{"type":"ack"}`. Pair map `BTCUSDT` <-> `BTC-USDT`.
4. Data: `{"type":"message","topic":"/market/match:BTC-USDT","subject":"trade.l3match","data":{"symbol","price","size","side","time","tradeId",...}}`;
   `time` is nanoseconds as a string: ms = ns / 1 000 000.
5. Keepalive: `{"id":"<n>","type":"ping"}` every `pingInterval` ms (about 18 s) from the token
   answer; `pong` counts as traffic. A token is per connection: a reconnect fetches a new one.
   An `error` frame (bad topic) logs once.

## Acceptance

- [ ] Behind its feature; `cargo build -p oxb_infra_feeds --features kucoin` passes; no new crate besides the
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
- 2026-12-09 in-progress → done (Dong Nguyen) in 1m: kucoin driver, fixture and contract test; token via reqwest (workspace pin)
