---
title: OXB-15.51 Reconciliation drift on futures margin
id: OXB-15.51
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: fix/oxb-15-51
blocked_by: []
specs: [LED-10, LED-53, FUT-25]
created: 2026-12-10
updated: "2026-12-10"
order: 51
started: "2026-12-10"
finished: "2026-12-10"
minutes: 13
---

# OXB-15.51 Reconciliation drift on futures margin

Plan: [OXB-15](./plan)

## Goal

The admin ledger reconciliation reports no `locked_holds` drift for an account with an open
futures position: a member's futures `locked` is its open holds plus its positions' margin, and the
run counts both.

## Spec

- LED-10: a module may keep funds in `locked` by its own entries when it names that lock source;
  the futures position margin is the one source.
- LED-53: `locked_holds` compares each member `locked` with Σ open holds + the lock sources, read on
  the run's snapshot through a `LockSource`.
- FUT-25 (new): where order and position margin sit, the entries that move position margin, and the
  lock source `futures_position_margin`.

## Brainstorm

Which side was wrong: the futures spec (FUT-13, FUT-16, RSK-25, RSK-34, RSK-52) keeps position
margin in `locked` with plain `trade`, `transfer`, `funding`, `liquidation` entries; a margin grows
(funding received, margin added), which a hold cannot do (LED-13 only shrinks one). Moving margin
to holds would need a new growable-hold primitive and touch every margin path. The ledger rule
(LED-53) was the narrow one: it ignored a documented lock. Chosen: reconciliation counts position
margin as a known lock source, read by the futures module on the same snapshot, which also makes
the check stronger (a margin that moved without its entry is now drift).

## Files owned

- Create: `apps/rust-api/crates/app/src/adapters/ledger_futures.rs`
- Modify: `apps/rust-api/crates/modules/ledger/src/{lib.rs,app/mod.rs,app/reconcile_job.rs,domain/reconcile.rs,infra/reconcile.rs}`,
  `apps/rust-api/crates/modules/futures/src/{app,infra}/accounts.rs`,
  `apps/rust-api/crates/app/src/{adapters/mod.rs,modules/ledger.rs}`,
  `apps/rust-api/crates/app/tests/futures_flows.rs`, `apps/specs/specs/oxbourse/{ledger,futures}.md`

## Steps

1. Spec: LED-10, LED-53, FUT-25.
2. Ledger: `LockSource` trait and `SourceLock`; `UseCases::with_lock_sources`,
   `LedgerModule::with_lock_sources`; the run reads every source on its snapshot and the
   `locked_holds` SQL adds them per account (a source with no account is drift too).
3. Futures: `app::accounts::position_margins` (Σ margin per member and settle asset).
4. `oxb_app`: adapter `LedgerFutures`, wired into the ledger module the API runs.
5. DB test `position_margin_reconciles_with_zero_drift_through_its_life`.

## Acceptance

- [x] The DB test opens, adds margin, adds to, reduces, funds, part-liquidates and closes positions
      with a resting order held, and each reconciliation has zero drift on the test asset; before
      the fix it fails at the open with `locked_holds` drift of the 5 000 margin on both members.
- [x] Double entry, LED-21 lock order and idempotency unchanged: no entry or lock changes, the
      check only reads.
- [x] Deployed databases: no migration or repair; the change is read-only and every margin move
      already posts its entry (FUT-25).

## Gates

- [x] `pnpm gates:rust`, `pnpm lint:spec`
- [x] DB suites: `pnpm test:rust -p oxb_mod_ledger -p oxb_mod_futures -p oxb_app`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 13m: reconciliation counts position margin as a lock source (FUT-25); DB test and suites pass
