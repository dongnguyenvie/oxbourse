---
title: "OXB-7.1 Crate oxb_engine_matching: order book, price levels, O(1) cancel"
id: OXB-7.1
kind: phase
plan: OXB-7
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-1
blocked_by: [OXB-2.8]
specs: [SPT-1]
created: 2026-12-09
updated: "2026-12-09"
order: 1
started: "2026-12-09"
finished: "2026-12-09"
minutes: 4
---

# OXB-7.1 Crate oxb_engine_matching: order book, price levels, O(1) cancel

Plan: [OXB-7](./plan)

## Goal

A pure book crate with documented API.

## Spec

SPT-1; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/engines/matching/**` (crate `oxb_engine_matching`)
- Modify: `apps/rust-api/Cargo.toml` (workspace member `crates/engines/*`), `apps/specs/specs/oxbourse/spot.md` (SPT-1), `Cargo.lock`

## Steps

1. No generator covers an engine crate (`rust:*` targets are modules); crate written by hand under `crates/engines/matching` (path from spot.md).
2. `OrderBook`: `insert`, `cancel` (O(1) unlink), `reduce` (fill in place), `best`, `front`, `depth`, `level_orders`, `orders`, `get`, `len`.

## Acceptance

- [x] Pure crate (no IO, only `thiserror`), documented public API, SPT-1 layout.

## Gates

- [x] `pnpm gates:rust`

## Notes

- Outside owned files: `tools/check_structure/check-structure.mjs` (new crate group `engines`, rules) and ENG-581 in engineering.md, needed by check:structure.
- Workspace `Cargo.toml` got `crates/engines/*` in `members` (outside a module; needed for the crate).
- Tests (SPT-21 property tests) are OXB-7.14.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 4m: crate oxb_engine_matching (crates/engines/matching): OrderBook with BTreeMap levels, arena FIFO, O(1) cancel, reduce, depth; engines group in check:structure
