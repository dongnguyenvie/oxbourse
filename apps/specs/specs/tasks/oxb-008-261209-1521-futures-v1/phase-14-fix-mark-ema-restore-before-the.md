---
title: "OXB-8.14 Fix: Mark EMA restore before the first basis sample"
id: OXB-8.14
kind: phase
plan: OXB-8
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-14
blocked_by: []
fixes: OXB-8.12
specs: [FUT-1, RSK-1, RSK-20, RSK-30]
created: 2026-12-09
updated: "2026-12-09"
order: 14
started: "2026-12-09"
finished: "2026-12-09"
minutes: 5
---

# OXB-8.14 Fix: Mark EMA restore before the first basis sample

Plan: [OXB-8](./plan) · found by [OXB-8.12](./phase-12-test-pnl-margin-liquidation-funding-tables)

## Bug

- Failing test: apps/rust-api/crates/engines/risk/tests/replay.rs › a_crash_before_the_first_basis_sample_replays_to_the_same_marks
- Expected: a restart at any step gives the same marks as a straight run (no EMA recorded → restored as None)
- Actual: A mark tick recorded before the basis EMA has its first sample carries basis_ema 0, and oxb_app::mark restores MarkPricer with Some(0) on restart, so the next sample moves a zero EMA by 2/(N+1) instead of seeding it: marks after a restart differ from an uninterrupted run (RSK-8 restore, RSK-23 determinism, EXC-22).: crash at step 5: Mark(5250, 497202) vs Mark(5250, 497237); the restored EMA is Some(0) instead of None

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-8.12.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-8.12 reruns the tests -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 5m: MarkPricer treats an EMA of 0 as unseeded (restore and step), RSK-8; replay test passes
