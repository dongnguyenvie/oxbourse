---
title: "RB-7.20 Fix: Expiry sweep publishes subscriptions.ended"
id: RB-7.20
kind: phase
plan: RB-7
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-20
blocked_by: []
fixes: RB-7.18
specs: [CHA-1, PHO-1, SAF-1, MOD-12, SUB-6, ENG-587]
created: 2026-11-08
updated: "2026-11-08"
order: 20
started: "2026-11-08"
finished: "2026-11-08"
minutes: 1
---

# RB-7.20 Fix: Expiry sweep publishes subscriptions.ended

Plan: [RB-7](./plan) · found by [RB-7.18](./phase-18-tests-h-subscriptions-unit-stubs-with)

## Bug

- Failing test: apps/rust-api/crates/modules/subscriptions/src/app/expiry_sweep_job.rs › expiry_sweep_publishes_ended
- Expected: subscriptions.ended is published (and subscription_ended tracked) when a due entitlement expires because the store cannot be asked
- Actual: expiry sweep never publishes subscriptions.ended when the store cannot be asked: the plan before is read after the entitlement is due, so it is already FREE: no event: plan_from_database(before) ignores entitlements past expires_at, so before is FREE and after_change does nothing

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-7.18.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); RB-7.18 reruns the tests -->

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 1m: plan_as_of reads the plan an instant before the transaction's expires_at, so the sweep publishes subscriptions.ended. Test still #[ignore]d: RB-7.18 to unignore.
