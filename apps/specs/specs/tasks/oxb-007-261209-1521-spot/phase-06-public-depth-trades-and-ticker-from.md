---
title: "OXB-7.6 Public depth, trades and ticker from engine events"
id: OXB-7.6
kind: phase
plan: OXB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-6
blocked_by: [OXB-7.3, OXB-4.7]
specs: [MKD-10, MKD-12]
created: 2026-12-09
updated: "2026-12-09"
order: 6
started: "2026-12-09"
finished: "2026-12-09"
minutes: 0
---

# OXB-7.6 Public depth, trades and ticker from engine events

Plan: [OXB-7](./plan)

## Goal

Depth snapshots and diffs with sequence numbers.

## Spec

MKD-10, MKD-12; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/app/src/marketdata/{mod,view}.rs`
- Modify: `apps/rust-api/crates/app/src/lib.rs` (module line), `apps/specs/specs/oxbourse/market-data.md` (MKD-13)

## Steps

1. <!-- generator commands first where one covers it, then hand edits -->

## Acceptance

- [ ] <!-- checkable result -->

## Gates

- [ ] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

Not done here (left to later phases): starting `run_feed` from the marketdata/matching service (needs OXB-7.5's event-log config and ENGINE_SHARDS); Postgres storage of trades and candles (MKD-10, MKD-11); 24 h ticker statistics (events carry no time); the REST depth snapshot operation (uses `MarketBoard::depth_snapshot`). Frames carry ticks and lots, not decimals.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 0m: marketdata module: depth view with update ids, public trades, ticker, run_feed publishing on depth/trades/ticker streams; MKD-13
