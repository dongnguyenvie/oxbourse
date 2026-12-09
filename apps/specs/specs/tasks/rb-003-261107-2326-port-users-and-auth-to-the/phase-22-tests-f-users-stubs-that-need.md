---
title: "RB-3.22 Tests F: users stubs that need Postgres (transactional use cases, outbox publishers, restore/purge/confirm/delete/unlink, data export job, repository reads)"
id: RB-3.22
kind: phase
plan: RB-3
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-22
blocked_by: [RB-3.21, RB-3.23]
specs: [ACC-1, ACC-30, ACC-90, ACC-100, ENG-580, ENG-592]
created: 2026-11-08
updated: "2026-11-08"
order: 22
started: "2026-11-08"
minutes: 8
rerun: yes
finished: "2026-11-08"
---

# RB-3.22 Tests F: users stubs that need Postgres (transactional use cases, outbox publishers, restore/purge/confirm/delete/unlink, data export job, repository reads)

Plan: [RB-3](./plan)

## Goal

The ~20 `rb_mod_users` stubs that need a database (transactional use cases, `publish_*` outbox rows, restore/purge/confirm/delete/unlink, the `build_data_export` job, repository reads) are real passing tests on Postgres; the list is in the Notes of RB-3.21.

## Spec

<!-- Rule IDs this phase implements or adds. Code cites them. -->

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: none (a `tests/` file per area is fine).
- Modify: the `#[cfg(test)] mod tests` blocks of `rb_mod_users` (stub bodies only).

## Steps

1. Get a Postgres: on 04 and 01 install or reuse Homebrew Postgres (`brew install postgresql@17` if missing), `initdb` in `~/.cache/pg-rb322`, own port, create a database, run the repo migrations as the earlier test phases did (see RB-3.10 Notes); stop and delete it at the end.
2. Fill the 20 stubs with `TEST_DATABASE_URL` tests; reuse the testkit boot helper. Bugs in implementation code become fix phases (`pnpm task fix RB-3.22 ...`).

## Acceptance

- [ ] `rg 'test ticket' apps/rust-api/crates/modules/users` returns nothing.
- [ ] `cargo test -p rb_mod_users` passes with `TEST_DATABASE_URL` set.

## Gates

- [ ] `pnpm gates:rust`, `pnpm format:check`. Before done: merge the plan branch and run them again.

## Notes

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 8m: Filled all 20 users stubs with Postgres tests (Harness::pg: real repo + outbox, fake auth/queue/storage/mail): publish_* outbox, onboarding/delete/restore/purge, email/phone confirm, unlink, data export job, repo reads. DB: Homebrew Postgres on port 55722 (no Docker here). Gates: rb_mod_users fmt/clippy/tests green; workspace gates:rust blocked by unrelated storeverify fixtures and a pubsub dead-code warning.
- 2026-11-08 done → blocked (Nolan): waiting for RB-3.23
- 2026-11-08 blocked → done (Nolan): 20 users Postgres tests pass 3x after ENG-582 testkit move; gates:rust and rust-api check:structure green
