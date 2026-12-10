---
title: "OXB-14.50 Fix: flows suite: a database per test"
id: OXB-14.50
kind: phase
plan: OXB-14
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-50
blocked_by: []
fixes: OXB-14.47
specs: [SEC-9, LED-20, SPT-14, ENG-592]
created: 2026-12-10
updated: "2026-12-10"
order: 50
started: "2026-12-10"
finished: "2026-12-10"
minutes: 1
---

# OXB-14.50 Fix: flows suite: a database per test

Plan: [OXB-14](./plan) · found by [OXB-14.47](./phase-47-fix-test-layout-move-the-remaining)

## Bug

- Failing test: `crates/app/tests/files_support_notifications_flows.rs` `listeners_drop_tokens_and_are_idempotent_on_replay`, `timed out: d1 dropped` beside the other tests
- Expected: passes however the suite's tests are scheduled
- Actual: listeners_drop_tokens_and_are_idempotent_on_replay times out beside its suite's other tests

## Files owned

- Modify: the suite above, `crates/kernel/testkit/src/lib.rs` (`IsolatedDb::url`)

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-14.47.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] `pnpm gates:rust`, `pnpm lint:spec`, the suite 10 runs of 12/12 on Postgres

## Notes

The tests shared one outbox table. A relay claims any row into its own in-process queue, so a
neighbour test could take an event and end before the job ran, and the event was lost. Reproduced
with a temporary relay without workers on the shared database; each rig now has a database of its own.
The bug is in the test, so the test is what changed.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 1m
