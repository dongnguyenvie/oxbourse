---
title: "OXB-12.7 Test: feed contract suites for new drivers, quorum and breaker"
id: OXB-12.7
kind: phase
plan: OXB-12
status: todo
area: test
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-12.1, OXB-12.2, OXB-12.3, OXB-12.4, OXB-12.5, OXB-12.6]
specs: [MKD-1, MKD-2, MKD-3, MKD-5, MKD-7, MKD-8, MKD-9, MKD-14]
created: 2026-12-09
updated: 2026-12-09
order: 7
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

- [ ] `cargo test -p oxb_infra_feeds --all-features` and `cargo test -p oxb_infra_index` green.
- [ ] Every rule of MKD-7..9 and MKD-14 has at least one test citing it.

## Gates

- [ ] `pnpm gates:rust` and `cargo test --workspace`.

## Notes

- htx (OXB-12.5): `fixtures/htx_trades.jsonl` decodes to BTCUSDT 64000.10 @ 1700000000090, ETHUSDT 3200.55 @ 1700000000185, ETHUSDT 3200.60 @ 1700000000190; the ack, the `{"ping":..}` and the `rep` frame yield none. Subscribe is one `{"sub":"market.<pair>.trade.detail","id":"<pair>"}` per pair. The driver module already holds a contract test.
- kucoin (OXB-12.3), fixture `kucoin_trades.jsonl`: expected ticks BTCUSDT 64000.1 @ 1700000000123, ETHUSDT 3200.55 @ 1700000000200, ETHUSDT 3200.60 @ 1700000000210 (ts_ms = time ns / 1 000 000); the server sends `welcome` first, then the client's subscribe is `/market/match:BTC-USDT,ETH-USDT`; the driver's own contract test is in `kucoin.rs`.

## Log
