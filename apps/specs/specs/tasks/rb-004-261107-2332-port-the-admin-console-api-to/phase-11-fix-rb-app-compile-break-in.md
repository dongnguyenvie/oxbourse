---
title: "RB-4.11 Fix: rb_app compile break in moderation_admin adapter"
id: RB-4.11
kind: phase
plan: RB-4
status: cancelled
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
order: 11
---

# RB-4.11 Fix: rb_app compile break in moderation_admin adapter

Plan: [RB-4](./plan) · found by [RB-4.6](./phase-06-tests-a-admin-contract-parity-with)

## Bug

- Failing test: crates/app/src/adapters/moderation_admin.rs › cargo build -p rb_app
- Expected: cargo build -p rb_app succeeds on plan/rb-3
- Actual: rb_app does not compile: moderation_admin.rs calls admin_users_consumers() without the Deps argument the merged RB-4.4 signature needs: E0061: admin_users_consumers() takes 1 argument (&Deps) but 0 supplied (moderation_admin.rs:38); fix: admin_users_consumers(&self.deps)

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

- 2026-11-08 todo → cancelled: fixed upstream in plan/rb-3 (admin_users_consumers call) before it was worked
