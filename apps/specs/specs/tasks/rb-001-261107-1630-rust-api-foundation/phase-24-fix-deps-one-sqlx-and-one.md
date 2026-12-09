---
title: "RB-1.24 Fix: deps: one sqlx and one redis version shared with apalis 0.7"
id: RB-1.24
kind: phase
plan: RB-1
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-24
blocked_by: []
fixes: RB-1.20
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 24
started: "2026-11-07"
finished: "2026-11-07"
minutes: 2
---

# RB-1.24 Fix: deps: one sqlx and one redis version shared with apalis 0.7

Plan: [RB-1](./plan) · found by [RB-1.20](./phase-20-tests)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: workspace sqlx and redis (and deadpool-redis) pinned to the versions apalis-sql / apalis-redis 0.7.4 use; rb_kernel_db, rb_infra_cache/pubsub and rb_infra_queue compile on them; the queue's postgres driver takes the app Db pool; cargo tree -d shows no second sqlx or redis
- Actual: apalis 0.7 pulls sqlx 0.8 and redis 0.32 while the workspace pins sqlx 0.9 and another redis, so two sqlx and two redis versions compile and the queue cannot share the app PgPool: sqlx 0.8 + 0.9, two redis versions

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-1.20.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-1.20 reruns the tests -->

## Notes

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 2m: Pinned workspace sqlx =0.8.6, redis =0.32.7, deadpool-redis =0.22.1 (the versions apalis-sql/apalis-redis 0.7.4 use); Cargo.lock regenerated; cargo tree -d shows one sqlx and one redis. gates:rust passes. Tests needed: integration - queue postgres driver on the app PgPool (RB-1.20); sqlx 0.8 API in rb_kernel_db unchanged (compiles).
