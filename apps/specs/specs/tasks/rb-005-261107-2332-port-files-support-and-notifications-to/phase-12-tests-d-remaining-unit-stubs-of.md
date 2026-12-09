---
title: "RB-5.12 Tests D: remaining unit stubs of notifications, support and files"
id: RB-5.12
kind: phase
plan: RB-5
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-5-12
blocked_by: [RB-5.11]
specs: [ENG-342, APP-15, NTF-1, NTF-7, MKT-1, MKT-7]
created: 2026-11-08
updated: "2026-11-08"
order: 12
started: "2026-11-08"
finished: "2026-11-08"
minutes: 25
---

# RB-5.12 Tests D: remaining unit stubs of notifications, support and files

Plan: [RB-5](./plan)

## Goal

The ~71 remaining `#[ignore = "test ticket: ..."]` stubs of `rb_mod_notifications` (51), `rb_mod_support` (14) and `rb_mod_files` (6) are real passing tests (in-memory fakes harness per module, same pattern as `crates/modules/auth/src/app/testing.rs`) or deleted as duplicates of existing tests.

## Spec

<!-- Rule IDs this phase implements or adds. Code cites them. -->

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `src/app/testing.rs` (`#[cfg(test)]`) in each module crate.
- Modify: the `#[cfg(test)] mod tests` blocks (stub bodies only).

## Steps

1. `rg 'test ticket' apps/rust-api/crates/modules/{notifications,support,files}`; context in the Notes of RB-5.6 and RB-5.7.
2. Build the fakes harness; fill each stub with a real assertion of the rule it names; transactional ones use the machine's test database (run notes); delete duplicates and say so in Notes.
3. Bugs in implementation code become fix phases (`pnpm task fix RB-5.12 ...`).

## Acceptance

- [ ] `rg 'test ticket'` over the three crates returns no ignored stub.
- [ ] `cargo test` of the three crates passes.

## Gates

- [ ] `pnpm gates:rust`, `pnpm format:check`. Before done: merge the plan branch and run them again.

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 25m: All ~71 stubs of rb_mod_notifications (51), rb_mod_support (14) and rb_mod_files (6) are real passing tests or deleted. Each module has an in-memory harness (notifications: app/testing.rs, real PgStore on the shared test DB with random ids, consumers/queue/push/mailer faked). Deleted as duplicates of existing tests: 6 files and support http stubs and 24 notifications http stubs. Ran on a Homebrew Postgres (TEST_DATABASE_URL, no Docker). Stub wording differs from the code in two places: schedule_campaign says a lost race cancels the job, but the code enqueues only after winning the transition, so the test covers a repeat schedule (CAMPAIGN_NOT_EDITABLE, one dispatch) and an enqueue failure restoring DRAFT; router_operations said four operations, the router has 16, the test asserts 16. Not asserted: queue handler options and schedules (pub(crate), not inspectable) and the receipts "logs other errors" branch (FakePush only yields DeviceNotRegistered). SNS verify seeds the key cache (the cert URL host check blocks local servers) with an in-test generated RSA key (v2) plus one openssl SHA-1 vector (v1); the cert fetch bounds test calls public_key against a local TCP server. No implementation bugs found, no fix phases.
