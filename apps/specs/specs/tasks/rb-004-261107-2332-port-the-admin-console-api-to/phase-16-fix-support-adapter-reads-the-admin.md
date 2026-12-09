---
title: "RB-4.16 Fix: Support adapter reads the admin role table"
id: RB-4.16
kind: phase
plan: RB-4
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-4-16
blocked_by: []
fixes: RB-4.8
specs: [ADM-1, ADM-4, ADM-15, ADM-40, ACC-80, APP-8]
created: 2026-11-08
updated: "2026-11-08"
order: 16
started: "2026-11-08"
finished: "2026-11-08"
minutes: 1
---

# RB-4.16 Fix: Support adapter reads the admin role table

Plan: [RB-4](./plan) · found by [RB-4.8](./phase-08-tests-c-close-rb-4-adapters)

## Bug

- Failing test: crates/app/src/adapters/support_admin.rs
- Expected: SupportAdmin answers grants from the admin module's role table (admin_port role_permissions)
- Actual: support adapter hard-codes the staff role table; TODO(RB-4.1) names a done phase: SupportAdmin matches roles by hand in a match arm; TODO(RB-4.1) still open

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-4.8.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-4.8 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 1m: SupportAdmin now answers from admin_port role table via rb_mod_admin::role_grants re-export (app may not depend on a *_port crate, ENG-581). Tests needed: SupportAdmin grants for moderator/admin/unknown.
