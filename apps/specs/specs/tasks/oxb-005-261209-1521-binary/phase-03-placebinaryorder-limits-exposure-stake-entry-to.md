---
title: "OXB-5.3 placeBinaryOrder: limits, exposure, stake entry to the pool"
id: OXB-5.3
kind: phase
plan: OXB-5
status: in-progress
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-3
blocked_by: [OXB-5.1, OXB-3.3]
specs: [BIN-10, BIN-11, BIN-15]
created: 2026-12-09
updated: "2026-12-09"
order: 3
started: "2026-12-09"
started_at: "2026-12-09T10:41:48.131Z"
---

# OXB-5.3 placeBinaryOrder: limits, exposure, stake entry to the pool

Plan: [OXB-5](./plan)

## Goal

Stakes are accepted only while open and within limits, as one ledger entry.

## Spec

BIN-10, BIN-11, BIN-15; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `crates/modules/binary/src/{app/place_binary_order.rs,domain/errors.rs,domain/orders.rs,http/place_binary_order.rs,infra/orders.rs}`, `crates/app/src/adapters/binary_ledger.rs`
- Modify: `crates/modules/binary` (Cargo.toml, lib.rs, app/http/infra/domain mod.rs), `crates/app/src/{adapters/mod.rs,modules/binary.rs}`, `crates/kernel/core/src/codes.rs` and `packages/core/src/constants/error-code.constant.ts` (codes `ROUND_NOT_OPEN`, `STAKE_OUT_OF_LIMITS`, `BINARY_EXPOSURE_LIMIT`), `apps/specs/specs/oxbourse/binary.md` (BIN-21, BIN-22)

## Steps

1. <!-- generator commands first where one covers it, then hand edits -->

## Acceptance

- [ ] <!-- checkable result -->

## Gates

- [ ] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
