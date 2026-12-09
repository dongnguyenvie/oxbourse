---
title: "OXB-7.2 Matching: limit, market, IOC, FOK, post-only, self-trade prevention, fees"
id: OXB-7.2
kind: phase
plan: OXB-7
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-2
blocked_by: [OXB-7.1]
specs: [SPT-2, SPT-4, SPT-5, SPT-6]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 7
---

# OXB-7.2 Matching: limit, market, IOC, FOK, post-only, self-trade prevention, fees

Plan: [OXB-7](./plan)

## Goal

Commands produce SPT-7 events deterministically.

## Spec

SPT-2, SPT-4, SPT-5, SPT-6; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/engines/matching/src/{command,event,matcher,spec}.rs`
- Modify: `apps/rust-api/crates/engines/matching/src/{lib,book}.rs` (exports; `OrderBook::side_orders`), `apps/specs/specs/oxbourse/spot.md` (SPT-2, SPT-4..7)

## Steps

1. No generator covers an engine crate; hand-written in `oxb_engine_matching`.
2. `SymbolSpec` (lot / tick-lot units in minor units, maker / taker bps, slippage cap) and `fee` rounding up (EXC-11).
3. `Command` (`Place` LIMIT GTC / IOC / FOK / post-only, MARKET by base or quote; `Cancel`; `CancelAll`) and `Event` (SPT-7).
4. `Matcher::execute`: pre-trade checks (duplicate, zero, overflow, post-only, FOK incl. STP), price-time loop at the maker price, STP `cancel-newest`, fees in the received asset, rest / cancel / done.

## Acceptance

- [x] Every command gives the SPT-7 event sequence written in spot.md; no IO, no floats (`clippy::float_arithmetic` denied), no hash-map iteration in output (EXC-22).

## Gates

- [x] `pnpm gates:rust`

## Notes

- Branch based on `task/oxb-7-1` (book crate not yet on `plan/oxb-7`).
- Events carry no sequence: the matching service (OXB-7.3) stamps the shard sequence.
- Spec additions: events `OrderRested`, `CancelRejected`; market `NoLiquidity` reject; quote market done on dust; `MARKET_MAX_SLIPPAGE_BPS` default 500.
- Tests (SPT-21 properties) are OXB-7.14; benches OXB-7.13.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 7m: Matcher in oxb_engine_matching: LIMIT GTC/IOC/FOK/post-only, MARKET by size or quote with slippage cap, price-time priority, STP cancel-newest, maker/taker fees rounded up; SPT-2/4/5/6/7 written
