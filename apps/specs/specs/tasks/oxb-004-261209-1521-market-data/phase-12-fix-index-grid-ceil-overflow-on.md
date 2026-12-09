---
title: "OXB-4.12 Fix: Index: grid_ceil overflow on extreme timestamps"
id: OXB-4.12
kind: phase
plan: OXB-4
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-4-12
blocked_by: []
fixes: OXB-4.9
specs: [MKD-1, MKD-2, MKD-21]
created: 2026-12-09
updated: "2026-12-09"
order: 12
started: "2026-12-09"
finished: "2026-12-09"
minutes: 4
---

# OXB-4.12 Fix: Index: grid_ceil overflow on extreme timestamps

Plan: [OXB-4](./plan) · found by [OXB-4.9](./phase-09-test-index-replay-determinism-and-fan)

## Bug

- Failing test: apps/rust-api/crates/infra/index/src/service.rs › grid_ceil_does_not_overflow
- Expected: grid_ceil(i64::MAX, 250) returns a grid multiple or saturates without panicking; a tick with an absurd timestamp is rejected instead of stepped to
- Actual: grid_ceil overflows (panic in debug, wrap in release) when a feed tick timestamp is near i64::MAX; the saturating_add result is then multiplied by the step unchecked, and a replayer fed such a tick first would also loop for ever stepping the grid: panic: attempt to multiply with overflow at service.rs grid_ceil

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-4.9.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-4.9 reruns the tests -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 4m: grid_ceil/grid_floor checked; ticks outside 0..=MAX_TS_MS dropped (MKD-27). Docker run: eventlog JetStream 6/6 pass, eventlog contract with TEST_DATABASE_URL 6/6 pass, index 19/19, feeds 21/21; marketdata crate has no Postgres-backed suites (only ignored stubs). No new bug found.
