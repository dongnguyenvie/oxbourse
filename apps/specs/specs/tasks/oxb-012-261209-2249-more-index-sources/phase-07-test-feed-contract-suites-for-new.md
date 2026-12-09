---
title: "OXB-12.7 Test: feed contract suites for new drivers, quorum and breaker"
id: OXB-12.7
kind: phase
plan: OXB-12
status: blocked
area: test
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-12-7
blocked_by: [OXB-12.1, OXB-12.2, OXB-12.3, OXB-12.4, OXB-12.5, OXB-12.6, OXB-12.8]
specs: [MKD-1, MKD-2, MKD-3, MKD-5, MKD-7, MKD-8, MKD-9, MKD-14]
created: 2026-12-09
updated: "2026-12-09"
order: 7
started: "2026-12-09"
rerun: yes
minutes: 7
---

# OXB-12.7 Test: feed contract suites for new drivers, quorum and breaker

Plan: [OXB-12](./plan)

## Goal

Each new driver passes the shared feed contract suite on its recorded messages, and the index's
weighted median, quorum and breaker are covered by table tests and a replay test; every bug found
becomes a fix phase.

## Spec

MKD-1, MKD-7 (driver contract and quote mapping), MKD-8, MKD-9, MKD-14 (weights, quorum, breaker), MKD-2,
MKD-3, MKD-5 (unchanged with defaults).

## Files owned

- Modify: the `#[cfg(test)] mod tests` of `crates/infra/feeds/src/{kraken,gate,kucoin,cryptocom,htx}.rs`
  (as in `okx.rs`: decode of the fixture equals the expected ticks, `Server` with `After::Close`
  and `After::Drop`, `run_reconnects`), `crates/infra/feeds/src/contract.rs` if a driver needs a
  pre-connect step (KuCoin token: a tiny REST stub next to `Server`; HTX: binary gzip frames).
- Modify: tests in `crates/infra/index/src/aggregate.rs` and `crates/infra/index/tests/`
  (replay with breaker), fixtures under `crates/infra/index/fixtures/` if needed.

## Steps

1. Per driver: decode test on its fixture, connect and subscribe message asserted on
   `Server::subscriptions`, keepalive answered (Crypto.com `respond-heartbeat`, HTX `pong`),
   unknown and ack frames yield no tick, a pair-not-listed ack logs and does not reconnect, a
   silent server triggers a reconnect within the heartbeat timeout.
2. Index tables: equal weights reproduce MKD-2/MKD-3 cases; weighted median with exact-half;
   `watched` source (weight 0); quorum 2 and 3 → `degraded` boundaries; disagreement trip with
   four sources split 2/2; jump trip; reset after `INDEX_BREAKER_RESET_MS`; no trip on mere
   staleness.
3. Registry: with feature `all`, `registry::names()` lists the eight feeds and `spawn` starts each
   one (against local `Server`s through `with_url` where the test needs traffic).
4. Replay: a recorded file with a breaker episode gives the same ticks and events twice (MKD-5).
5. `cargo test --workspace`; each failure in implementation code: `pnpm task fix OXB-12.7 "..."`.

## Acceptance

- [x] `cargo test -p oxb_infra_feeds --all-features` and `cargo test -p oxb_infra_index` green.
- [x] Every rule of MKD-7..9 and MKD-14 has at least one test citing it.

## Gates

- [ ] `pnpm gates:rust` and `cargo test --workspace`.

## Notes

- htx (OXB-12.5): `fixtures/htx_trades.jsonl` decodes to BTCUSDT 64000.10 @ 1700000000090, ETHUSDT 3200.55 @ 1700000000185, ETHUSDT 3200.60 @ 1700000000190; the ack, the `{"ping":..}` and the `rep` frame yield none. Subscribe is one `{"sub":"market.<pair>.trade.detail","id":"<pair>"}` per pair. The driver module already holds a contract test.
- kucoin (OXB-12.3), fixture `kucoin_trades.jsonl`: expected ticks BTCUSDT 64000.1 @ 1700000000123, ETHUSDT 3200.55 @ 1700000000200, ETHUSDT 3200.60 @ 1700000000210 (ts_ms = time ns / 1 000 000); the server sends `welcome` first, then the client's subscribe is `/market/match:BTC-USDT,ETH-USDT`; the driver's own contract test is in `kucoin.rs`.
- kucoin (OXB-12.3), fixture `kucoin_trades.jsonl`: expected ticks BTCUSDT 64000.1 @ 1700000000123, ETHUSDT 3200.55 @ 1700000000200, ETHUSDT 3200.60 @ 1700000000210 (ts_ms = time ns / 1 000 000); the server sends `welcome` first, then the client's subscribe is `/market/match:BTC-USDT,ETH-USDT`; the driver's own contract test is in `kucoin.rs`.
- htx (OXB-12.5): `fixtures/htx_trades.jsonl` decodes to BTCUSDT 64000.10 @ 1700000000090, ETHUSDT 3200.55 @ 1700000000185, ETHUSDT 3200.60 @ 1700000000190; the ack, the `{"ping":..}` and the `rep` frame yield none. Subscribe is one `{"sub":"market.<pair>.trade.detail","id":"<pair>"}` per pair. The driver module already holds a contract test.

- OXB-12.7 result: each new driver's tests gained ack/unknown frames yield none, a refused pair logged without reconnect (MKD-7), a malformed frame is `Protocol` and `run` reconnects, keepalive (kraken/gate app ping on paused time, kucoin ping at the token `pingInterval`, cryptocom `respond-heartbeat` id 42, htx `{"pong":n}` on gzip binary frames), a silent server reconnected by the heartbeat; `tests/registry.rs` (eight names, `spawn`), `tests/live.rs` (opt-in, `--ignored`: kraken, gate, kucoin, cryptocom and htx all gave a BTCUSDT trade on 2026-12-09). Index: weight, quorum and breaker tables in `aggregate.rs`, `tests/breaker_replay.rs` over `fixtures/breaker_episode.jsonl`. Bug: OXB-12.8 (an unquotable symbol stops the whole feed; `unquotable_symbol_is_skipped_not_fatal` ignored in four drivers). Readers: binary and market maker read through `IndexLog`, which skips breaker records; while frozen `latest` keeps the last pre-trip tick (not degraded, only aging), so the market maker's `index_stale_ms` withdraws, binary finds no tick in its window and voids; no mark reader exists yet (RSK-1 not built).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → blocked (Dong Nguyen): waiting for OXB-12.8
