---
title: "OXB-9.23 Fix: a mirror batch cancelled after its order is accepted replays with another plan and hits IDEMPOTENCY_CONFLICT"
id: OXB-9.23
kind: phase
plan: OXB-9
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-9-23
blocked_by: []
specs: [CPY-22, CPY-23, CPY-27, CPY-28]
created: 2026-12-10
updated: "2026-12-10"
order: 23
started: "2026-12-10"
finished: "2026-12-10"
minutes: 2
---

# OXB-9.23 Fix: a mirror batch cancelled after its order is accepted replays with another plan and hits IDEMPOTENCY_CONFLICT

Plan: [OXB-9](./plan)

## Goal

A copy whose futures order was accepted but whose outcome was not recorded (the batch was cancelled or the process stopped between `place` and `settle_many`) replays with the plan it had, not a plan recomputed from the changed position and balances, so the futures order key is idempotent on replay and the copy ends `placed`, never `failed` by `IDEMPOTENCY_CONFLICT`.

## Spec

CPY-22, CPY-23, CPY-27, CPY-28 (found while merging OXB-9.22; the spec must say the plan of a copy is fixed once its margin moves).

## Brainstorm


## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: a migration (unique timestamp later than 20261210181200) adding the planned order (`plan jsonb`) to `copy_mirrors`.
- Modify: `crates/modules/copytrading/src/app/mirror.rs` (`prepare_batch`, `prepare`, `size`, `work`, `place`), `infra/mirrors.rs`, `copy-trading.md` (CPY-27, CPY-28); test: `copytrading_flows`.

## Steps

1. Finding (OXB-9.22 merge review): `prepare_batch` commits the margin transfer, then `complete` places the orders, then `settle_many` records the outcome: three steps. A cancel between step 1 and the order is safe (the copy stays `pending`, the margin sits in the wallet's futures account, the replay sizes `shortfall <= 0` and places the same order under the key `copy:<leadFillKey>:o`). A cancel after the order is accepted and before `settle_many` is not: the replay re-plans from the wallet's new position and balances (`size` reads `money.position`, `money.free`), so the reduce or open quantity differs and the same futures key meets another payload, `place_futures_order` answers `IDEMPOTENCY_CONFLICT`, the copy is retried 5 times and ends `failed` although its order exists. The margin key `copy-margin:<walletId>:<leadFillKey>` also lacks the `:<amount>` that CPY-28 names.
2. Persist the plan with the copy in the `prepare_batch` transaction (the sized `Job`: reduce and open quantities, prices, leverage, margin), and make `work`/`prepare_batch` place the persisted plan on a copy that already has one instead of calling `size` again; key the margin transfer `copy-margin:<walletId>:<leadFillKey>:<amount>` per CPY-28.
3. Test: place with a venue that accepts the order and then fails or is cancelled before `settle_many`, run the engine again, and assert one order, one margin entry, outcome `placed`.

## Acceptance

- [x] a copy interrupted after its order was accepted replays to `placed` with one order and one margin entry; no `IDEMPOTENCY_CONFLICT` on replay.

## Gates

- [x] `pnpm gates:rust`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 2m: plan jsonb on copy_mirrors (migration 20261210181201) written with the margin move; a copy with a plan replays it and moves no margin; margin key copy-margin:<walletId>:<leadFillKey>:<amount> built by the engine; CPY-27 says the plan is fixed once the margin moves; tests: answer lost and batch cancelled after the order, both replay to placed with one order and one margin entry
