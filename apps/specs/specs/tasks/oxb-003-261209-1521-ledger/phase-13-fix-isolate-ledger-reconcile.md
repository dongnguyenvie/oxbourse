---
title: "OXB-3.13 Fix: isolate ledger_reconcile"
id: OXB-3.13
kind: phase
plan: OXB-3
status: done
area: test
model: haiku
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-master-check
blocked_by: []
fixes: OXB-3.11
specs: [LED-1, LED-3, WAL-2]
created: 2026-12-10
updated: "2026-12-10"
order: 13
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-3.13 Fix: isolate ledger_reconcile

Plan: [OXB-3](./plan) · found by [OXB-3.11](./phase-11-test-ledger-conservation-property-tests-and)

## Bug

- Failing test: cargo test --workspace on one shared Postgres
- Expected: reconciliation test passes in any suite order
- Actual: ledger_reconcile reads the whole shared test ledger, so it fails when another suite's rows or corrupted balances are in the same database: drift 12 on the shared ledger

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-3.11.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (the gate command of the area (pnpm gates:<area>); pnpm format:check (markdown is formatted by hand)); OXB-3.11 reruns the tests -->

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: ledger_reconcile runs on its own database (testkit isolated_db), passes after the whole workspace on one shared DB
