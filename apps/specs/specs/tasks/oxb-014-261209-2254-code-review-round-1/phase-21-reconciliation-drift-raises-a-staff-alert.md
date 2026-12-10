---
title: OXB-14.21 Reconciliation drift raises a staff alert
id: OXB-14.21
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-21
blocked_by: []
specs: [LED-50, LED-53]
created: 2026-12-09
updated: "2026-12-10"
order: 21
started: "2026-12-09"
finished: "2026-12-10"
minutes: 4
---

# OXB-14.21 Reconciliation drift raises a staff alert

Plan: [OXB-14](./plan)

## Goal

A `ledger.reconciliationDrifted` event notifies staff as LED-50/53 say.

## Spec

LED-50, LED-53; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** `RECONCILIATION_DRIFTED` (`apps/rust-api/crates/modules/ledger_port/src/lib.rs:219`) is published (`apps/rust-api/crates/modules/ledger/src/app/publish_reconciliation_drifted.rs:17`) but nothing subscribes; LED-50/53 (`apps/specs/specs/oxbourse/ledger.md:64,67`) call it "the admin alert a staff notification listens to".

## Expected

A listener in `admin` (or `notifications`) that alerts staff with `exchange:ledger_read`; or narrow the spec.

## Files owned

- Create: a listener in `apps/rust-api/crates/modules/admin/src/app/` (`pnpm gen rust:event …`)
- Modify: `apps/rust-api/crates/modules/admin/src/lib.rs`, `apps/rust-api/crates/app/src/modules/admin.rs`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 4m: admin listens to ledger.reconciliationDrifted and mails ledger-drift-alert to active staff with exchange:ledger_read; LED-53 updated
