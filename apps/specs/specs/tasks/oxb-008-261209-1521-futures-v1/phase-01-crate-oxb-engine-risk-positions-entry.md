---
title: "OXB-8.1 Crate oxb_engine_risk: positions, entry price, realized and unrealized PnL"
id: OXB-8.1
kind: phase
plan: OXB-8
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-1
blocked_by: [OXB-2.8]
specs: [RSK-2, RSK-4, RSK-5]
created: 2026-12-09
updated: "2026-12-09"
order: 1
started: "2026-12-09"
finished: "2026-12-09"
minutes: 6
---

# OXB-8.1 Crate oxb_engine_risk: positions, entry price, realized and unrealized PnL

Plan: [OXB-8](./plan)

## Goal

Pure risk crate with documented API.

## Spec

RSK-2; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/engines/risk/` (`Cargo.toml`, `src/lib.rs`, `src/position.rs`,
  `src/book.rs`)
- Modify: `apps/specs/specs/oxbourse/futures.md` (RSK-4, RSK-5),
  `apps/rust-api/Cargo.lock` (new workspace member)

## Steps

1. No `pnpm gen` target covers an engine crate; `crates/engines/risk` is written by hand on the
   pattern of `crates/engines/matching` (strict lint profile, `#![deny(missing_docs)]`).
2. `ContractUnits` (`quote_per_tick_lot` of the matching spec), `Position` (direction, size,
   entry value), `Position::apply_fill` (increase, reduce, close, flip) returning `FillEffect`
   with realized PnL, `unrealized_pnl` / `notional` / `entry_price` at a mark.
3. `PositionBook`: one symbol's positions by member, `apply_trade` for both sides of a matching
   `Trade`, all-or-nothing.
4. Spec: RSK-4 (entry value, rounding of a partial reduction) and RSK-5 (one-way netting, flip).

## Acceptance

- [x] Pure crate `oxb_engine_risk` (kernel and sibling engines only), integer minor units, no
      floats; documented API (RSK-2, RSK-4, RSK-5).
- [x] Unrealized PnL = size × (mark − entry) long, size × (entry − mark) short, exact.
- [x] Realized PnL on each reduction, rounded against the member, exact over a position's life.

## Gates

- [x] `pnpm gates:rust`; plan branch merged and gates run again.

## Notes

- `Cargo.lock` gains the new member; no new external dependency.
- Table tests (RSK-40) belong to OXB-8.12; margin, liquidation price and funding to 8.3, 8.5, 8.6.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 6m: oxb_engine_risk: ContractUnits, Position (entry value, apply_fill increase/reduce/close/flip, realized PnL against member, unrealized PnL, notional, entry price), PositionBook.apply_trade; spec RSK-4, RSK-5
