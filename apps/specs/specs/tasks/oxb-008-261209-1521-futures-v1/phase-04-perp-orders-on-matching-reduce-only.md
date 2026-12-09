---
title: "OXB-8.4 Perp orders on matching: reduce-only, stop, TP/SL triggers"
id: OXB-8.4
kind: phase
plan: OXB-8
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-4
blocked_by: [OXB-8.3, OXB-7.3]
specs: [FUT-3, FUT-4, FUT-6, FUT-7, FUT-8, FUT-9, FUT-10]
created: 2026-12-09
updated: "2026-12-09"
order: 4
started: "2026-12-09"
finished: "2026-12-09"
minutes: 5
---

# OXB-8.4 Perp orders on matching: reduce-only, stop, TP/SL triggers

Plan: [OXB-8](./plan)

## Goal

Triggers fire from mark or last ticks deterministically.

## Spec

FUT-3, FUT-4, FUT-6, and FUT-7..10 written here; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/engines/risk/src/orders.rs`
- Modify: `apps/rust-api/crates/engines/risk/src/lib.rs`, `apps/rust-api/crates/app/src/matching/mod.rs`
  (engine name `perp`), `apps/specs/specs/oxbourse/futures.md` (FUT-7..10)

## Steps

1. Pure module `orders.rs` in `oxb_engine_risk` (no generator covers an engine module):
   `admit_order` (reduce-only against the position, resize, would-trigger, margin by `check_order`),
   `TriggerBook` (conditional orders by id, `on_tick` on mark or last ticks, OCO TP/SL groups, arming
   by parent fill), `reduce_only_excess` for resting reduce-only orders.
2. `PERP_ENGINE` and `ShardSettings::perp` on the matching service.
3. Spec FUT-7..10.

## Acceptance

- [x] Same ticks over the same trigger book and positions give the same commands in the same order
  (id order, no wall clock, BTreeMap only; FUT-6, FUT-7, EXC-22).
- [x] A reduce-only order never increases a position: refused at placement on a flat or same-side
  position, resized at trigger, cancelled when nothing is left (FUT-4, FUT-9, FUT-10).

## Gates

- [x] `pnpm gates:rust`

## Notes

- No mark price yet (OXB-8.2 not merged): the risk service feeds `PriceTick`s; the service loop that
  reads mark and last ticks, the gateway REST operations and the error codes `REDUCE_ONLY_REJECTED`,
  `WOULD_IMMEDIATELY_TRIGGER` (`packages/core`) are OXB-8.7.
- TP/SL margin is the taker fee only (reduce-only, RSK-7); the risk service releases it on
  `TriggerAction::Cancelled`.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 5m: oxb_engine_risk orders: admit_order (reduce-only, resize, would-trigger, margin), TriggerBook on mark/last ticks with OCO TP/SL and parent arming, reduce_only_excess; matching engine name perp; spec FUT-7..10
