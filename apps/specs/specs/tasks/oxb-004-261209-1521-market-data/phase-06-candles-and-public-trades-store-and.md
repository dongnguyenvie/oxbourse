---
title: OXB-4.6 Candles and public trades store and candles operation
id: OXB-4.6
kind: phase
plan: OXB-4
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-4-6
blocked_by: [OXB-4.5]
specs: [MKD-10, MKD-11]
created: 2026-12-09
updated: "2026-12-09"
order: 6
started: "2026-12-09"
finished: "2026-12-09"
minutes: 5
---

# OXB-4.6 Candles and public trades store and candles operation

Plan: [OXB-4](./plan)

## Goal

UTC-aligned candles stored and served for index and market symbols.

## Spec

MKD-10, MKD-11; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: crates/modules/marketdata (oxb_mod_marketdata), crates/app/src/modules/marketdata.rs, migrations/20261209170601_marketdata_candles.sql
- Modify: crates/app/src/modules/mod.rs and crates/app/Cargo.toml (module line), Cargo.lock, spec market-data.md (MKD-11)

## Steps

1. `pnpm gen rust:module marketdata`, `rust:operation marketdata candles get /candles`, `rust:migration marketdata candles`; then the store, the folds and the query.

## Acceptance

- [x] Index ticks and public trades fold into 1m..1d UTC-aligned candles (idempotent).
- [x] `GET /v1/candles` serves market and index series.

## Gates

- [x] `pnpm gates:rust`, check:schema-names, check:migrations, lint:spec

## Notes

- Not wired: nothing calls `MarketdataModule::writer()` yet (`record_index_tick`, `record_trade`). The index service (`oxb_infra_index`) and `oxb_app::marketdata` (OXB-7.6, not on this branch) call it when both land; the `candles.<symbol>.<interval>` realtime frame is OXB-4.7.
- Partitions exist for 2026-12..2027-12 plus a default; a job creating later months is not in this ticket.
- openapi.yaml is generated; `pnpm generate` not run (web Orval may fail, see brief).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 5m: oxb_mod_marketdata: candles + public_trades store (monthly partitions), index/trade folds, GET /v1/candles, MKD-11 spec
