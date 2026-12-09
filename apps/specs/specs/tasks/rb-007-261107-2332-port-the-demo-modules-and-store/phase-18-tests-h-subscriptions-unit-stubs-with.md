---
title: "RB-7.18 Tests H: subscriptions unit stubs with in-memory harness"
id: RB-7.18
kind: phase
plan: RB-7
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-18
blocked_by: [RB-7.12, RB-7.20]
specs: [CHA-1, PHO-1, SAF-1, MOD-12, SUB-6, ENG-587]
created: 2026-11-08
updated: "2026-11-08"
order: 18
started: "2026-11-08"
rerun: yes
minutes: 0
finished: "2026-11-08"
---

# RB-7.18 Tests H: subscriptions unit stubs with in-memory harness

Plan: [RB-7](./plan)

## Goal

The remaining `#[ignore = "test ticket: ..."]` use-case, http and lib stubs of subscriptions (29 stubs) are real passing tests (with an in-memory fakes harness per module, same pattern as `crates/modules/auth/src/app/testing.rs`) or deleted as duplicates of existing tests.

## Spec

<!-- Rule IDs this phase implements or adds. Code cites them. -->

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `src/app/testing.rs` (`#[cfg(test)]`) in the module crate(s).
- Modify: the `#[cfg(test)] mod tests` blocks (stub bodies only).

## Steps

1. `rg 'test ticket' apps/rust-api/crates/modules/<module>`; counts and context are in the Notes of RB-7.9, RB-7.10 and RB-7.14.
2. Build the in-memory fakes harness; fill each stub with a real assertion of the rule it names; transactional ones use the machine's test database (run notes); delete duplicates of existing tests and say so in Notes.
3. Bugs in implementation code become fix phases (`pnpm task fix RB-7.18 ...`).

## Acceptance

- [ ] `rg 'test ticket'` over these crates returns no ignored stub.
- [ ] `cargo test` of these crates passes.

## Gates

- [ ] `pnpm gates:rust`, `pnpm format:check`. Before done: merge the plan branch and run them again.

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): waiting for RB-7.20
- 2026-11-08 blocked → done (Nolan): All 29 stubs are real tests in subscriptions (34 passing over a fake repository and the storeverify fakes, plus 1 ignored test for the bug in RB-7.20); none deleted as a duplicate. Use cases: entitlements, store notifications, apply, restore, App Store, Google Play, purge, provider, reconcile, my_subscription, expiry sweep; lib router and jobs; 8 http tests. Transaction paths need TEST_DATABASE_URL (an empty database is enough) and return early without it. unique_violation moved to rb_kernel_testkit (ENG-582). Bug found: the expiry sweep never publishes subscriptions.ended (RB-7.20).
