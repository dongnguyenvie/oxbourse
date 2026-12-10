---
title: "OXB-14.47 Fix: test layout: move the remaining DB tests out of src/"
id: OXB-14.47
kind: phase
plan: OXB-14
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-47
blocked_by: [OXB-14.50]
fixes: OXB-14.29
specs: [SEC-9, LED-20, SPT-14, ENG-592]
created: 2026-12-10
updated: "2026-12-10"
order: 47
started: "2026-12-10"
minutes: 0
rerun: yes
finished: "2026-12-10"
---

# OXB-14.47 Fix: test layout: move the remaining DB tests out of src/

Plan: [OXB-14](./plan) · found by [OXB-14.29](./phase-29-test-layout-shared-fakes-db-tests)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: <!-- what the spec / test expects -->
- Actual: test layout: move the remaining DB tests out of src/

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-14.29.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-14.29 reruns the tests -->

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: DB tests of files, notifications, support, users and infra/audit moved to each crate's tests/ (harness in tests/harness, compiled by the unit tests too as in 14.29); items the moved tests reach became pub
- 2026-12-10 done → blocked (Dong Nguyen): waiting for OXB-14.50
- 2026-12-10 blocked → done (Dong Nguyen)
