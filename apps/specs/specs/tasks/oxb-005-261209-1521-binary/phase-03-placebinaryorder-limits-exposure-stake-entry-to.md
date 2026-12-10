---
title: "OXB-5.3 placeBinaryOrder: limits, exposure, stake entry to the pool"
id: OXB-5.3
kind: phase
plan: OXB-5
status: done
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
finished: "2026-12-09"
minutes: 9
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

- Side and book are inline enums in the contract (`BinarySide` UP/DOWN, `BinaryBook`), not core enums; OXB-5.7 may promote them (ENG-320).
- Paper (PAP-7): `book: paper` posts to the paper `binary_pool`; demo-mode gating (PAP-4, withdrawn) is not enforced here.
- Potential payout and exposure semantics are BIN-22; no realtime `binary.order` event yet (OXB-5.5).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 9m: placeBinaryOrder: POST /v1/binary/orders, round lock, limits, exposure, one binary_stake entry to binary_pool, idempotent, real and paper
