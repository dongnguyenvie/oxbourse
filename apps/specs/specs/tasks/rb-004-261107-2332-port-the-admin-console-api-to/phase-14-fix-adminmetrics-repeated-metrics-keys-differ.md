---
title: "RB-4.14 Fix: adminMetrics repeated metrics keys differ from Go"
id: RB-4.14
kind: phase
plan: RB-4
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-4-14
blocked_by: []
fixes: RB-4.6
specs: [ADM-1, ADM-4, ADM-15, ADM-40, ACC-80, APP-8]
created: 2026-11-08
updated: "2026-11-08"
order: 14
started: "2026-11-08"
finished: "2026-11-08"
minutes: 4
---

# RB-4.14 Fix: adminMetrics repeated metrics keys differ from Go

Plan: [RB-4](./plan) · found by [RB-4.6](./phase-06-tests-a-admin-contract-parity-with)

## Bug

- Failing test: crates/app/tests/go_parity.rs › go_and_rust_admin_answer_the_same
- Expected: same answer as Go for ?metrics=A&metrics=B (or an agreed documented behaviour)
- Actual: adminMetrics takes the metrics query as repeated keys (metrics=A&metrics=B) in Rust but only the first key in Go (both declare explode:false, the documented form is a comma list): Go returns only A, Rust returns A and B

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-4.6.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-4.6 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 4m: adminMetrics now reads only the first metrics key as a comma list, as Go (explode:false); doc text updated. Tests needed: go_parity metrics=A&metrics=B.
