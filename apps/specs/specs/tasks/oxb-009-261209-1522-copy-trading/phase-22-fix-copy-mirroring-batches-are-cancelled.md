---
title: "OXB-9.22 Fix: copy mirroring batches are cancelled with their dispatcher"
id: OXB-9.22
kind: phase
plan: OXB-9
status: done
area: rust
model: haiku
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-22
blocked_by: []
fixes: OXB-9.11
specs: [CPY-1, CPY-20, CPY-30]
created: 2026-12-10
updated: "2026-12-10"
order: 22
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-9.22 Fix: copy mirroring batches are cancelled with their dispatcher

Plan: [OXB-9](./plan) · found by [OXB-9.11](./phase-11-test-mirroring-idempotency-isolation-profit-share)

## Bug

- Failing test: oxb_app --test copytrading_flows shutdown_with_batches_in_flight_cancels_them
- Expected: no batch outlives the dispatcher and no connection stays in use after the abort
- Actual: run_dispatch spawns its batch tasks detached, so aborting the dispatcher at shutdown leaves them running with their database connections and the pool close waits on them until the shutdown deadline: a batch task outlived its dispatcher

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-9.11.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-9.11 reruns the tests -->

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: run_dispatch keeps its batch tasks in a JoinSet, so aborting the dispatcher drops them; the new flows test fails on the detached version and passes now
