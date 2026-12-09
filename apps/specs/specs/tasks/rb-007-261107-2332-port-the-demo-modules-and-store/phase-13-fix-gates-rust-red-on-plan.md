---
title: "RB-7.13 Fix: gates:rust red on plan/rb-3: OkAckOutputBody import and pubsub clippy"
id: RB-7.13
kind: phase
plan: RB-7
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-13
blocked_by: []
fixes: RB-7.10
specs: [CHA-1, PHO-1, SAF-1, MOD-12, SUB-6, ENG-587]
created: 2026-11-08
updated: "2026-11-08"
order: 13
started: "2026-11-08"
finished: "2026-11-08"
minutes: 3
---

# RB-7.13 Fix: gates:rust red on plan/rb-3: OkAckOutputBody import and pubsub clippy

Plan: [RB-7](./plan) · found by [RB-7.10](./phase-10-tests-b-chat-moderation-and-subscription)

## Bug

- Failing test: pnpm gates:rust
- Expected: green
- Actual: pnpm gates:rust (clippy) fails on plan/rb-3: unresolved import rb_kernel_http::OkAckOutputBody in rb_mod_notifications, and a clippy failure in rb_infra_pubsub (reported by the RB-7.9 worker). Find what renamed OkAckOutputBody (RB-5.9 aligned the OK schema name with Go: OKOutputBody), fix the imports, fix the pubsub clippy warnings without changing behaviour, and run pnpm gates:rust to green on the merged tip: clippy errors

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-7.10.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-7.10 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 3m: gates:rust green on plan/rb-3 tip 4ad5371d (merged). rb_kernel_http re-exports OkAckOutputBody (kernel/http/src/lib.rs:30) so the notifications import resolves; clippy -D warnings clean, no pubsub warnings reproduce. No code change needed on this tip.
