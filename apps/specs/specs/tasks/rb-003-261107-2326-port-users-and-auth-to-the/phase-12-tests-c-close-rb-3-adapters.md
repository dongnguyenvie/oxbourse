---
title: "RB-3.12 Tests C: close RB-3, adapters, boot, success criteria"
id: RB-3.12
kind: phase
plan: RB-3
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-12
blocked_by: [RB-3.10, RB-3.11, RB-3.15, RB-3.16, RB-3.18, RB-3.19, RB-3.20]
specs: [ENG-441, ENG-570]
created: 2026-11-07
updated: "2026-11-08"
order: 12
started: "2026-11-08"
rerun: yes
minutes: 5
finished: "2026-11-08"
---

# RB-3.12 Tests C: close RB-3, adapters, boot, success criteria

Plan: [RB-3](./plan)

## Goal

RB-3 is closed: tests A and B and every fix phase merged, no unexplained ignored test, every no-op adapter names a later phase, the Rust app boots single and cluster with users and auth, and the plan success criteria are ticked.

## Spec

ENG-441, ENG-570, ENG-592; plan *Success criteria*.

## Files owned

- Modify: test files only; plan *Success criteria* checkboxes in `plan.md`

## Steps

1. `grep -rn 'test ticket:' apps/rust-api/crates/modules/{users,auth}*`: each left has a reason, or becomes a fix phase.
2. `grep -rn 'TODO(RB-' apps/rust-api/crates/app/src/adapters`: each names a phase that is not done yet; one naming a done phase becomes a fix phase.
3. Boot `rb_bin_api` single (memory drivers, migrated Postgres) and sign in with email OTP end to end with curl; boot `rb_bin_api --worker=false` + `rb_bin_worker` (cluster, Redis) and run `users.purge-sweep` once.
4. `pnpm typecheck:all`, `pnpm gen:check`; tick the success criteria that hold, list the others with the reason.

Always: Docker only where it works (RB-1 notes: 01 mini-m4 or 04 lap-m2; a local Postgres on a 557xx port is fine); containers `rb-3-12-*`, removed after. Postgres is migrated with `pnpm --filter api db:migrate` (goose owns the schema, ENG-593), tests read `TEST_DATABASE_URL`. Fill the `#[ignore = "test ticket: …"]` stubs the implementation phases left (`grep -rn 'test ticket:' apps/rust-api/crates/modules`) and the *Tests needed* lines of their Notes before writing new files. A bug in implementation code becomes `pnpm task fix RB-3.12 "<wrong behaviour>" --area rust --test "<file::name>" --expected "…" --actual "…"`; never fix implementation code here; a wrong test is fixed here. Commit `test: <what>`, last line `RB-3.12`; merge `plan/rb-3` (never rebase) before the final gate.

## Acceptance

- [ ] Every success criterion is ticked or listed in Notes as open with the reason.

## Gates

- [ ] `pnpm --filter rust-api test` (DB suites on, `TEST_DATABASE_URL` set) passes; every remaining ignored test of this scope has a reason or a fix phase.
- [ ] `pnpm check:rust-contract`, `pnpm gates:rust`, `pnpm format:check`.
- [ ] `pnpm typecheck:all`, `pnpm gen:check`, `pnpm task check`.
- [ ] Before done: merge `plan/rb-3` and run them again. Bugs open: `pnpm task status <id> blocked` (the fix phases are its blockers), never done.

## Notes

- Stubs: `test ticket:` left in auth (28) and users (36) are RB-3.17's scope (UseCases harness); other modules' are their plans'.
- Adapters: `TODO(RB-3.5)` users_auth and `TODO(RB-3.9)` admin_metrics name done phases -> fix RB-3.18, RB-3.19. Others name RB-4.1 / RB-7.x (not done): fine.
- Boot (podman stack, test-stack.sh): single: phone OTP sign-up (+consent) -> /v1/me 200 -> signOut -> /v1/me 401 "session ended". Cluster (redis; api --worker=false + rb_bin_worker): sign-in ok; worker claimed the 08:00 UTC ticks of users.purge-sweep and users.export-expiry, no errors. Email OTP boot is 500 (Rust SMTP requires STARTTLS, Mailpit has none) -> fix RB-3.20.
- `cargo test --workspace` with TEST_DATABASE_URL on goose-migrated Postgres: 368 passed, 0 failed, 383 ignored (stubs of later plans and RB-3.17).
- check:rust-contract: 10 differences, all admin-users / admin metrics / moderation schemas (RB-4.x, RB-7.x), none in users/auth. task check ok. format:check ok.
- Formatted crates/app/tests/demo_modules_http.rs (rustfmt drift from another phase; gen:check "rust format").
- Open success criteria: Go session accepted by Rust and back (no Go process run here); `gates:rust` / `typecheck:all` rerun after RB-3.18..20.


- Rerun after RB-3.18..20 (second worker): email OTP boot works through Mailpit in single (sign-up -> /v1/me 200 -> signOut -> /v1/me 401 "session ended") and cluster (api --worker=false + worker up, sign-in ok). The purge-sweep tick is hourly; this run did not wait for 09:00 UTC (the 08:00 tick was claimed in the first run). `cargo test --workspace`: one failure, `admin_http::metrics_report_contract_and_refusals` (repeated `metrics` keys), already RB-4.14. `gates:rust`, `check:enums`, `check:schema-names`, `gen:check`, `task check`, i18n/api/deps/errors checks pass; `check:rust-contract` lists 6 differences, all RB-4 admin schemas, so `typecheck:all` stops there.

## Log

- 2026-11-08 waiting for RB-3.15 too
- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): waiting for RB-3.18
- 2026-11-08 waiting for RB-3.19 too
- 2026-11-08 waiting for RB-3.20 too
- 2026-11-08 blocked → done (Nolan): boot single+cluster email OTP, gates, contract (users/auth/realtime clean); open: Go<->Rust session interop, typecheck:all red on RB-4 admin diffs
