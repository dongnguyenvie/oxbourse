---
title: "RB-3.21 Tests E: users module UseCases harness and the remaining users unit stubs"
id: RB-3.21
kind: phase
plan: RB-3
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-21
blocked_by: [RB-3.16]
specs: [ACC-1, ACC-30, ACC-90, ACC-100, ENG-580, ENG-592]
created: 2026-11-08
updated: "2026-11-08"
order: 21
started: "2026-11-08"
minutes: 9
finished: "2026-11-08"
---

# RB-3.21 Tests E: users module UseCases harness and the remaining users unit stubs

Plan: [RB-3](./plan)

## Goal

`rb_mod_users` has a `UseCases` test harness (in-memory fakes, same pattern as the auth harness `crates/modules/auth/src/app/testing.rs` from RB-3.17) and each of its ~50 remaining `#[ignore = "test ticket: ..."]` use-case stubs is a real passing test or deleted as a duplicate of an existing test.

## Spec

<!-- Rule IDs this phase implements or adds. Code cites them. -->

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `crates/modules/users/src/app/testing.rs` (`#[cfg(test)]`).
- Modify: the `#[cfg(test)] mod tests` blocks of the users use cases (stub bodies only).

## Steps

1. Read the auth harness and `rg 'test ticket' apps/rust-api/crates/modules/users`.
2. Write the users harness; fill each stub with a real assertion of the rule it names; transactional ones that need Postgres use the machine's test database as in the run notes; delete duplicates and say so in Notes.
3. Bugs in implementation code become fix phases (`pnpm task fix RB-3.21 ...`).

## Acceptance

- [ ] `rg 'test ticket' apps/rust-api/crates/modules/users` returns no ignored stub.
- [ ] `cargo test -p rb_mod_users` passes.

## Gates

- [ ] `pnpm gates:rust`, `pnpm format:check`. Before done: merge the plan branch and run them again.

## Notes

Done (no Postgres): harness `crates/modules/users/src/app/testing.rs` (in-memory repo, exports repo, accounts, consent, blocks, photos, queue, cache, storage, mail; `Harness::new()` / `with_user`). 27 users unit tests pass: me, require_consent, update_locale, member, members (paging and `INVALID_CURSOR`), update_onboarding, my_identities, complete_onboarding refusals, email and phone availability, request email and phone change, request and download data export, link identity (plus the Apple grant), schedule_purge payload, restore rate limit, build-data-export dedupe, purge sweep, export expiry, revoke Apple grant, admin sections, router operations. No stub was deleted as a duplicate.

Left (20 stubs still `#[ignore = "test ticket: ..."]`, all need Postgres: use cases that call `db.begin()` or repo queries): complete_onboarding (repo), confirm_email_change, confirm_phone_change, delete_account, unlink_identity, restore_account, purge_account job, publish_onboarded / deleted / restored / purged (outbox rollback), build_data_export job, admin_directory search, and the repo reads in safety_reads, member_metrics, notifications_reads, chats_reads, support_reads, my_data_export, subscriptions_reads. No Postgres was reachable in this session (Docker off, no Laradock), so they stay for a follow-up with a test database.

Environment: the worktree has no `node_modules`, so `pnpm format:check` (prettier) and `lint:names` (ls-lint) could not run; `cargo fmt` and the cargo gates (check, clippy, structure) pass.
- closed by coordinator: 27 unit tests done; the 20 Postgres-dependent stubs move to RB-3.22

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): 20 Postgres-only users stubs left; no test database reachable (see Notes)
- 2026-11-08 blocked → done (Nolan)
