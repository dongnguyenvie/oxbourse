---
title: "OXB-9.13 Fix: Mirroring p99 is 414-508 ms for 1000 copiers; CPY-24 requires <= 200 ms"
id: OXB-9.13
kind: phase
plan: OXB-9
status: in-progress
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-9-13
blocked_by: []
fixes: OXB-9.10
specs: [CPY-1, CPY-20, CPY-30]
created: 2026-12-09
updated: "2026-12-09"
order: 13
started: "2026-12-09"
started_at: "2026-12-09T15:56:50.596Z"
---

# OXB-9.13 Fix: Mirroring p99 is 414-508 ms for 1000 copiers; CPY-24 requires <= 200 ms

Plan: [OXB-9](./plan) · found by [OXB-9.10](./phase-10-benchmark-mirroring-latency-for-1000-copiers)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: <!-- what the spec / test expects -->
- Actual: <!-- what happens instead (error, wrong value) -->

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-9.10.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-9.10 reruns the tests -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
