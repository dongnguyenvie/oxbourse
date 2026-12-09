---
title: "RB-7.21 Fix: Replace remaining TODO(RB-7.x) adapter no-ops"
id: RB-7.21
kind: phase
plan: RB-7
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-21
blocked_by: []
fixes: RB-7.11
specs: [CHA-1, PHO-1, SAF-1, MOD-12, SUB-6, ENG-587]
created: 2026-11-08
updated: "2026-11-08"
order: 21
started: "2026-11-08"
finished: "2026-11-08"
minutes: 0
---

# RB-7.21 Fix: Replace remaining TODO(RB-7.x) adapter no-ops

Plan: [RB-7](./plan) · found by [RB-7.11](./phase-11-tests-c-close-rb-7-and)

## Bug

- Failing test: apps/rust-api/crates/app/src/adapters (grep TODO(RB-)
- Expected: no TODO(RB- naming a done phase; adapters read photos, moderation flags/reports
- Actual: Adapters still no-op for done phases: TODO(RB-7.3) photos in admin_users.rs:241; TODO(RB-7.6)/(RB-7.7) flagged/open-report/report-member ids in users_admin_index.rs; TODO(RB-7.6) shared guards in moderation_admin.rs; TODO(RB-3.6) identities in users safety_reads.rs: 5 TODO(RB-7.3/7.6/7.7/3.6) markers remain

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-7.11.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-7.11 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 0m: Photos admin section, flagged/open-report/reported-member reads from safety moderation repo, identities (phone/email) in users safety reads, admin moderation_reads helper without a second guard bind; all 5 TODO markers gone; gates:rust pass
