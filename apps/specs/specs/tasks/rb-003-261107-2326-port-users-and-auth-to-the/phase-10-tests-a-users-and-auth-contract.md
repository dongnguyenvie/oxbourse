---
title: "RB-3.10 Tests A: users and auth contract parity with Go, repositories on Postgres"
id: RB-3.10
kind: phase
plan: RB-3
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-3-10
blocked_by: [RB-3.2, RB-3.3, RB-3.4, RB-3.5, RB-3.6, RB-3.7, RB-3.8, RB-3.9, RB-3.13, RB-3.14]
specs: [ENG-592, ENG-593]
created: 2026-11-07
updated: "2026-11-08"
order: 10
started: "2026-11-08"
rerun: yes
minutes: 9
finished: "2026-11-08"
---

# RB-3.10 Tests A: users and auth contract parity with Go, repositories on Postgres

Plan: [RB-3](./plan)

## Goal

The 34 users and auth operations answer the same as Go on the same data, and every users / auth repository passes on a goose-migrated Postgres.

## Spec

ENG-592, ENG-593, ENG-441; ACC-90..96, ACC-100..108.

## Files owned

- Create: test files under `apps/rust-api/crates/modules/{users,auth}/tests/` where no stub exists
- Modify: `apps/rust-api/crates/app/tests/go_parity.rs` (users and auth cases)
- Modify: test stubs in `crates/modules/{users,auth,users_port,auth_port}/**`
- Modify: `apps/rust-api/crates/kernel/testkit` (builders for users, sessions, identities: additive)

## Operations, tables, jobs, events

- `pnpm check:rust-contract`: 34 users / auth operations served, 0 differing.
- Repositories: `users`, `identities`, `sessions`, `consents`, `data_exports`.

## Steps

1. Run `pnpm generate` and `pnpm check:rust-contract`; any difference is a fix phase.
2. Repository tests on Postgres for every `infra/` method of users and auth (CRUD, paging cursors, conflicts, purge deletes the registry rows).
3. Extend `go_parity.rs`: seed one member with a session minted by Go (`pnpm --filter api seed` or SQL), then compare Go and Rust answers for every read operation and the refusals (401, 404, 422, 409) of the write operations; a Go session token is accepted by Rust and a Rust one by Go.
4. HTTP tests (tower `oneshot`) for each operation: success shape, problem codes, guard refusals.

Always: Docker only where it works (RB-1 notes: 01 mini-m4 or 04 lap-m2; a local Postgres on a 557xx port is fine); containers `rb-3-10-*`, removed after. Postgres is migrated with `pnpm --filter api db:migrate` (goose owns the schema, ENG-593), tests read `TEST_DATABASE_URL`. Fill the `#[ignore = "test ticket: …"]` stubs the implementation phases left (`grep -rn 'test ticket:' apps/rust-api/crates/modules`) and the *Tests needed* lines of their Notes before writing new files. A bug in implementation code becomes `pnpm task fix RB-3.10 "<wrong behaviour>" --area rust --test "<file::name>" --expected "…" --actual "…"`; never fix implementation code here; a wrong test is fixed here. Commit `test: <what>`, last line `RB-3.10`; merge `plan/rb-3` (never rebase) before the final gate.

## Acceptance

- [ ] Every operation has an HTTP test and a parity case or a reason in Notes; repositories covered.

## Gates

- [ ] `pnpm --filter rust-api test` (DB suites on, `TEST_DATABASE_URL` set) passes; every remaining ignored test of this scope has a reason or a fix phase.
- [ ] `pnpm check:rust-contract`, `pnpm gates:rust`, `pnpm format:check`.
- [ ] `go_parity` run with `GO_API_PORT` and `RUST_API_PORT` set (both APIs on one seeded DB, Go with `TZ=UTC`).
- [ ] Before done: merge `plan/rb-3` and run them again. Bugs open: `pnpm task status <id> blocked` (the fix phases are its blockers), never done.

## Notes

- DB: a local Homebrew Postgres on port 55710 (goose-migrated) was used because Docker's disk is read-only on this machine; removed after.
- Done: repository tests for every `infra/` method of auth (sessions, consents, identities, contacts, purge) and users (users, onboarding, directory, auth members, delete/restore/purge, mail audience, data exports, archive reads): `crates/modules/{auth,users}/tests/store.rs`. HTTP tests in `crates/app/tests/users_auth_http.rs` (in process, real modules, goose DB): a 401 table over the 25 member operations, public operations, the email OTP flow (cooldown, wrong code, CONSENT_REQUIRED), me / onboarding / locale / identities, consent, sessions (refresh rotation, reuse revokes the session as in Go, revoke, sign out, sign out everywhere), members, data exports, account deletion.
- Bug filed and fixed: RB-3.14 (Rust booted without a throwaway JWT pair outside production); merged from plan/rb-3, the tests no longer generate their own pair.
- Also done after RB-3.14: HTTP cases for email change, phone sign-in and phone change, restore account with its token, social sign-in and linking (a bad provider token answers 401 INVALID_ID_TOKEN; no provider fakes, so the success path is not covered), download before the export is ready. Live `go_parity` run done: Go (`TZ=UTC GOTOOLCHAIN=auto go run ./cmd/api`, PORT=7421) and Rust (`rb_bin_api`, PORT=7422) on one DB with one JWT pair, `GO_API_PORT=7421 RUST_API_PORT=7422 TEST_DATABASE_URL=... cargo test -p rb_app --test go_parity`; a token minted by the test is accepted by both; members cursors are opaque and differ in text (Go trims a trailing zero of the instant) but each API accepts the other's. Still stubs, left to RB-3.11 / RB-3.12: the `unit:` / job / event tests.
- Note: the kernel runs `after_commit` hooks spawned, so a session cache entry drops a few ms after sign-out; tests poll for it.

## Log

- 2026-11-08 waiting for RB-3.13 too
- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): waiting for RB-3.14
- 2026-11-08 blocked → done (Nolan): users and auth repository, HTTP and live Go parity tests pass on a local Postgres (55710)
