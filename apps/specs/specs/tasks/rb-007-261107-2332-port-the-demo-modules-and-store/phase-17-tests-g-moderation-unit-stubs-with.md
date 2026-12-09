---
title: "RB-7.17 Tests G: moderation unit stubs with in-memory harness"
id: RB-7.17
kind: phase
plan: RB-7
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-17
blocked_by: [RB-7.12]
specs: [CHA-1, PHO-1, SAF-1, MOD-12, SUB-6, ENG-587]
created: 2026-11-08
updated: "2026-11-08"
order: 17
started: "2026-11-08"
finished: "2026-11-08"
minutes: 19
---

# RB-7.17 Tests G: moderation unit stubs with in-memory harness

Plan: [RB-7](./plan)

## Goal

The remaining `#[ignore = "test ticket: ..."]` use-case, http and lib stubs of moderation (47 stubs) are real passing tests (with an in-memory fakes harness per module, same pattern as `crates/modules/auth/src/app/testing.rs`) or deleted as duplicates of existing tests.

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
3. Bugs in implementation code become fix phases (`pnpm task fix RB-7.17 ...`).

## Acceptance

- [ ] `rg 'test ticket'` over these crates returns no ignored stub.
- [ ] `cargo test` of these crates passes.

## Gates

- [ ] `pnpm gates:rust`, `pnpm format:check`. Before done: merge the plan branch and run them again.

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 19m: All 47 stubs replaced (29 app, 18 http, router_operations); none deleted. Deviation: transactional tests use the real PgStore against a test Postgres (TEST_DATABASE_URL, tests skip without it) plus fakes for other modules, not a 40-method in-memory repo; test SQL in infra/testsql.rs (ENG-582). Docker was broken, so a Homebrew Postgres on port 55717 was used and stopped after. Shared tables, so assertions are relative. No implementation bugs found, no fixes filed.
