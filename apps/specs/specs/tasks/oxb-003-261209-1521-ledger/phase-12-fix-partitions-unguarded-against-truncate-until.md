---
title: "OXB-3.12 Fix: Partitions unguarded against TRUNCATE until the first maintenance run"
id: OXB-3.12
kind: phase
plan: OXB-3
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-12
blocked_by: []
fixes: OXB-3.11
specs: [LED-1, LED-3, WAL-2]
created: 2026-12-09
updated: "2026-12-09"
order: 12
started: "2026-12-09"
finished: "2026-12-09"
minutes: 29
---

# OXB-3.12 Fix: Partitions unguarded against TRUNCATE until the first maintenance run

Plan: [OXB-3](./plan) · found by [OXB-3.11](./phase-11-test-ledger-conservation-property-tests-and)

## Bug

- Failing test: crates/modules/ledger/tests/ledger_pg.rs › partitions_are_guarded_when_created
- Expected: every partition ledger_ensure_partitions creates has its <partition>_no_truncate trigger, so TRUNCATE is refused with LEDGER_APPEND_ONLY from creation
- Actual: ledger_ensure_partitions (called by the OXB-3.1 migration and by ledger.partition-maintenance) creates ledger_entries_YYYYMM / ledger_postings_YYYYMM partitions without their <partition>_no_truncate trigger; only the daily job (17 3 * * * UTC) adds it afterwards. A freshly migrated database therefore accepts TRUNCATE ledger_postings_<current month> for every role until the first job run, against LED-4 (TRUNCATE refused for every role, the owner included). Fix: create the guard inside ledger_ensure_partitions when it creates a partition (new migration replacing the function and guarding existing partitions); keep the job's guard pass as the safety net.: new partitions (e.g. ledger_entries_202704..202812 from ledger_ensure_partitions(24)) have no guard; after migrate up, ledger_entries_202612..202703 and ledger_postings_202612..202703 are unguarded

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-3.11.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-3.11 reruns the tests -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 29m: New migration 20261209170800_ledger_guard_new_partitions adds ledger_guard_partitions() and replaces ledger_ensure_partitions to call it, so every partition gets its <partition>_no_truncate trigger at creation; it also guards existing partitions. LED-40 updated; the job's guard pass stays as the safety net. Verified on a throwaway Postgres 18: partitions_are_guarded_when_created and all ledger suites pass (ledger_guards 3/3), TRUNCATE ledger_postings_<current month> refused with LEDGER_APPEND_ONLY right after migrate. gates:rust ok, lint:spec 0 duplicates.
