---
title: "OXB-4.12 Fix: Index: grid_ceil overflow on extreme timestamps"
id: OXB-4.12
kind: phase
plan: OXB-4
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: []
fixes: OXB-4.9
specs: [MKD-1, MKD-2, MKD-21]
created: 2026-12-09
updated: 2026-12-09
order: 12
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
