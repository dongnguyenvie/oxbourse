---
title: OXB-14.33 Spot market candles from trades
id: OXB-14.33
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-33
blocked_by: [OXB-14.7]
specs: [MKD-10, MKD-11, MKD-25, MKD-30, SPT-10]
created: 2026-12-09
updated: "2026-12-10"
order: 33
started: "2026-12-09"
finished: "2026-12-10"
minutes: 11
---

# OXB-14.33 Spot market candles from trades

Plan: [OXB-14](./plan)

## Goal

Spot markets chart their own trades: fills of `evt.spot.<shard>` fold into `market` candles (all six intervals) at the event log record time, with `candles.<symbol>.<interval>` frames; index candles stay for futures index and binary.

## Spec

MKD-30 (new), MKD-10, MKD-11, MKD-25.

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `crates/app/src/marketdata/candles.rs`, `crates/app/tests/spot_candles.rs`
- Modify: `infra/eventlog` (`Record.ts_ms`), `modules/marketdata` (`record_trade` returns candles, `Candle::to_json`), `app/src/marketdata/mod.rs`, `adapters/spot_marketdata_depth.rs`, `index_service.rs`, `market-data.md`

## Steps

1. Add `ts_ms` to the event log `Record` (memory clock, JetStream publish time).
2. `record_trade` returns the changed candles; `CandleFold` converts ticks and lots with the market units and folds at the record time.
3. Wire the fold into the spot depth feed (`Sinks`); spec MKD-30; tests.

## Acceptance

- [ ] fold, gaps and replay tests pass (`spot_candles`, eventlog clock test)

## Gates

- [ ] `pnpm gates:rust`, `pnpm lint:spec`

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 11m: Spot trades fold into market candles at the event log record time (MKD-30); fold/gap/replay test passed on Postgres before the final fmt.
