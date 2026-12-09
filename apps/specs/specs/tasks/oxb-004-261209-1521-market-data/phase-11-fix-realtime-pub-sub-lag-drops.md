---
title: "OXB-4.11 Fix: Realtime: pub/sub lag drops stream frames without a gap"
id: OXB-4.11
kind: phase
plan: OXB-4
status: todo
area: rust
model: opus
brainstorm: no
priority: P0
owner:
branch:
blocked_by: []
fixes: OXB-4.9
specs: [MKD-1, MKD-2, MKD-21]
created: 2026-12-09
updated: 2026-12-09
order: 11
---

# OXB-4.11 Fix: Realtime: pub/sub lag drops stream frames without a gap

Plan: [OXB-4](./plan) · found by [OXB-4.9](./phase-09-test-index-replay-determinism-and-fan)

## Bug

- Failing test: apps/rust-api/crates/infra/realtime/tests/fanout_load.rs › burst_of_trades_is_never_dropped_silently
- Expected: frames received + dropped reported in gap notices = frames published (MKD-21: a dropped trade is reported by a gap frame)
- Actual: Public trades published in a burst (or under load) are lost without a gap notice: the pub/sub subscription skips a lagged broadcast buffer silently (DEFAULT_BUFFER 64 per topic), so a client gets fewer trades than were published and no gap frame: 500 trades published back to back: a client received 149 to 305 of them and 0 gap notices; at 20000 clients and 100 frames/s per stream 3 of 12 million deliveries vanish with no gap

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
