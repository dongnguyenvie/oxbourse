---
title: "RB-3.19 Fix: Users member-metrics provider for admin metrics"
id: RB-3.19
kind: phase
plan: RB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-19
blocked_by: []
fixes: RB-3.12
specs: [ACC-1, ACC-30, ACC-90, ACC-100, ENG-580, ENG-592]
created: 2026-11-08
updated: "2026-11-08"
order: 19
started: "2026-11-08"
finished: "2026-11-08"
minutes: 2
---

# RB-3.19 Fix: Users member-metrics provider for admin metrics

Plan: [RB-3](./plan) · found by [RB-3.12](./phase-12-tests-c-close-rb-3-adapters)

## Bug

- Failing test: apps/rust-api/crates/app/src/adapters/admin_metrics.rs › metrics
- Expected: DAU/WAU/MAU, sign-ups, onboarding completions from users like Go member_metrics.go
- Actual: admin_metrics has no member metrics (TODO(RB-3.9) names a done phase): no source; users module has no member-metrics provider

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-3.12.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-3.12 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 2m: Added rb_mod_users::member_metrics (DAU/WAU/MAU, sign-up ids, onboarding completions) and rb_mod_auth::platform_reads (per-platform DAU, first-session platform); admin_metrics MembersSource replaces the no-op like Go member_metrics.go. Tests needed: repo active_counts windows, first_platforms oldest session, MembersSource platform dimensions.
