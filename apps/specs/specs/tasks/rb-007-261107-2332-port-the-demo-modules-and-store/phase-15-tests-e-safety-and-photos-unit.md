---
title: "RB-7.15 Tests E: safety and photos unit stubs with in-memory harness"
id: RB-7.15
kind: phase
plan: RB-7
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-15
blocked_by: [RB-7.12, RB-7.19]
specs: [CHA-1, PHO-1, SAF-1, MOD-12, SUB-6, ENG-587]
created: 2026-11-08
updated: "2026-11-09"
order: 15
started: "2026-11-09"
finished: "2026-11-09"
minutes: 3
---

# RB-7.15 Tests E: safety and photos unit stubs with in-memory harness

Plan: [RB-7](./plan)

## Goal

The remaining `#[ignore = "test ticket: ..."]` use-case, http and lib stubs of safety and photos (12 + 16 stubs) are real passing tests (with an in-memory fakes harness per module, same pattern as `crates/modules/auth/src/app/testing.rs`) or deleted as duplicates of existing tests.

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
3. Bugs in implementation code become fix phases (`pnpm task fix RB-7.15 ...`).

## Acceptance

- [ ] `rg 'test ticket'` over these crates returns no ignored stub.
- [ ] `cargo test` of these crates passes.

## Gates

- [ ] `pnpm gates:rust`, `pnpm format:check`. Before done: merge the plan branch and run them again.

## Notes

## Log

- 2026-11-08 waiting for RB-7.19 too
- 2026-11-09 todo → in-progress (Nolan)
- 2026-11-09 in-progress → done (Nolan) in 3m: Safety (12) and photos (16) stubs are real tests on in-memory harnesses; Postgres-backed transaction tests skip without TEST_DATABASE_URL
