---
title: "RB-4.9 Fix: Admin metrics job kinds differ from Go"
id: RB-4.9
kind: phase
plan: RB-4
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
fixes: RB-4.6
specs: [ADM-1, ADM-4, ADM-15, ADM-40, ACC-80, APP-8]
created: 2026-11-08
updated: "2026-11-08"
order: 9
finished: "2026-11-08"
---

# RB-4.9 Fix: Admin metrics job kinds differ from Go

Plan: [RB-4](./plan) · found by [RB-4.6](./phase-06-tests-a-admin-contract-parity-with)

## Bug

- Failing test: grep job kinds in apps/api/module vs apps/rust-api/crates
- Expected: identical strings
- Actual: Rust job kinds admin.metrics-daily and admin.metrics-backfill differ from Go (admin.metrics.daily, admin.metrics.backfill); Go and Rust share the queue tables during the port, so kinds must be identical: rename in rb_mod_admin (jobs, schedule registration, tests) and check every other Rust job kind against grep of apps/api/module for the same string: dash vs dot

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

closed: wrong ticket, job kinds follow ENG-102. The Rust names `admin.metrics-daily` / `admin.metrics-backfill` are `<lane>.<job-kebab>`; Go's dotted names violate ENG-102; Go uses memory/redis queues and Rust uses apalis on Postgres, so no store is shared. No code changed, gates not run.

## Log

- 2026-11-08 todo → done: closed: wrong ticket, job kinds follow ENG-102 (Rust admin.metrics-daily / admin.metrics-backfill are kebab per <lane>.<job-kebab>; Go dotted names violate ENG-102 and Go/Rust queues share no store). No code changed; gates not run because nothing changed.
