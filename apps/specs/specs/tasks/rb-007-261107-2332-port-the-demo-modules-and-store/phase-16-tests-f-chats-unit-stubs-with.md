---
title: "RB-7.16 Tests F: chats unit stubs with in-memory harness"
id: RB-7.16
kind: phase
plan: RB-7
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-16
blocked_by: [RB-7.12]
specs: [CHA-1, PHO-1, SAF-1, MOD-12, SUB-6, ENG-587]
created: 2026-11-08
updated: "2026-11-08"
order: 16
started: "2026-11-08"
finished: "2026-11-08"
minutes: 3
---

# RB-7.16 Tests F: chats unit stubs with in-memory harness

Plan: [RB-7](./plan)

## Goal

The remaining `#[ignore = "test ticket: ..."]` use-case, http and lib stubs of chats (30 stubs) are real passing tests (with an in-memory fakes harness per module, same pattern as `crates/modules/auth/src/app/testing.rs`) or deleted as duplicates of existing tests.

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
3. Bugs in implementation code become fix phases (`pnpm task fix RB-7.16 ...`).

## Acceptance

- [ ] `rg 'test ticket'` over these crates returns no ignored stub.
- [ ] `cargo test` of these crates passes.

## Gates

- [ ] `pnpm gates:rust`, `pnpm format:check`. Before done: merge the plan branch and run them again.

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 3m: All chats stubs are real tests: in-memory fakes harness (app/testing.rs, auth pattern) plus Postgres-backed ones that skip when TEST_DATABASE_URL is unset; 11 http tests and router_operations (stub text said seven operations, the router has 11). No duplicates deleted (the full-stack tests in crates/app/tests/demo_modules_http.rs stay). Docker was broken, so a Homebrew postgres@18 on port 55716 ran the DB tests and was stopped afterwards. The RB-7.9 repository test list_conversations_orders_by_activity_and_pages was a wrong test (a conversation needs a message to be listed, CHA-21) and was fixed in place, no implementation bug. Validation errors are 422 VALIDATION_FAILED. Test-only SQL lives in infra/testsql.rs and the router helper in http/testcall.rs to satisfy check:structure (ENG-582).
