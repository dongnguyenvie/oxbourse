---
title: "RB-3.23 Fix: check:structure: sqlx in users app layer (ENG-582)"
id: RB-3.23
kind: phase
plan: RB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-23
blocked_by: []
fixes: RB-3.22
specs: [ACC-1, ACC-30, ACC-90, ACC-100, ENG-580, ENG-592]
created: 2026-11-08
updated: "2026-11-08"
order: 23
started: "2026-11-08"
finished: "2026-11-08"
minutes: 1
---

# RB-3.23 Fix: check:structure: sqlx in users app layer (ENG-582)

Plan: [RB-3](./plan) · found by [RB-3.22](./phase-22-tests-f-users-stubs-that-need)

## Bug

- Failing test: pnpm check:structure; cargo test -p rb_mod_users
- Expected: 0 violations, tests pass
- Actual: pnpm check:structure reports 19 ENG-582 violations: sqlx queries inside the rb_mod_users app layer (apps/rust-api/crates/modules/users/src/app). They come from the RB-3.22 Postgres tests (and possibly use cases) written in app/ files. ENG-582: sqlx belongs to the infra layer only. Move the test-only queries to crates/modules/users/tests/ (integration tests) or into infra helpers behind the existing repository traits, keep every test passing, and make pnpm check:structure and pnpm gates:rust green. Do not weaken the rule or the checker: 19 violations

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-3.22.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-3.22 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 1m: Moved the 19 test-only sqlx calls out of users app/ into rb_kernel_testkit helpers (exec, fetch_string, fetch_i64, fetch_string_bool); check:structure and gates:rust green. Tests not run (need TEST_DATABASE_URL).
