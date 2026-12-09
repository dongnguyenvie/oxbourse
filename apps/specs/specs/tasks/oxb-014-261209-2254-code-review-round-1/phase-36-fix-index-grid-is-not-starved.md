---
title: "OXB-14.36 Fix: index grid is not starved by always-ready ticks"
id: OXB-14.36
kind: phase
plan: OXB-14
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-35
blocked_by: []
fixes: OXB-14.31
specs: [SEC-9, LED-20, SPT-14, ENG-592]
created: 2026-12-10
updated: "2026-12-10"
order: 36
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-14.36 Fix: index grid is not starved by always-ready ticks

Plan: [OXB-14](./plan) · found by [OXB-14.31](./phase-31-test-regressions-for-the-p0-and)

## Bug

- Failing test: oxb_infra_index service::tests::a_flood_of_ready_ticks_does_not_starve_the_grid
- Expected: the grid publishes within 3 s under a flood of ready ticks
- Actual: the index loop starves under MARKET_REPLAY_SPEED=0 with MARKET_REPLAY_LOOP: its biased select read ready ticks before the grid timer, so a replay that never waits kept it from publishing: no index tick within 3 s

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-14.31.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-14.31 reruns the tests -->

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: index select checks the grid timer before the ticks; test a_flood_of_ready_ticks_does_not_starve_the_grid fails on the old order, passes now
