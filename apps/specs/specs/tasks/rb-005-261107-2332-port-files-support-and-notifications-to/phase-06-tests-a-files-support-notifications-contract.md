---
title: "RB-5.6 Tests A: files, support, notifications contract parity, repositories on Postgres"
id: RB-5.6
kind: phase
plan: RB-5
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-5-6
blocked_by: [RB-5.1, RB-5.2, RB-5.3, RB-5.4, RB-5.5, RB-5.9]
specs: [ENG-592, ENG-593]
created: 2026-11-07
updated: "2026-11-08"
order: 6
started: "2026-11-08"
rerun: yes
minutes: 17
finished: "2026-11-08"
---

# RB-5.6 Tests A: files, support, notifications contract parity, repositories on Postgres

Plan: [RB-5](./plan)

## Goal

The 24 operations answer the same as Go on the same data, and every files / support / notifications repository passes on a goose-migrated Postgres.

## Spec

ENG-592, ENG-593, ENG-441.

## Files owned

- Create: test files under `apps/rust-api/crates/modules/{files,support,notifications}/tests/` where no stub exists
- Modify: `apps/rust-api/crates/app/tests/go_parity.rs` (cases of these tags)
- Modify: test stubs in `crates/modules/{files,support,notifications}*/**`
- Modify: `apps/rust-api/crates/kernel/testkit` (builders: additive)

## Operations, tables, jobs, events

- `pnpm check:rust-contract`: 24 operations served, 0 differing.
- Repositories: `files`, `support_requests`, `push_tokens`, `notification_preferences`, `marketing_consents`, `marketing_consent_events`, `email_suppressions`, `campaigns`, `campaign_deliveries`.

## Steps

1. Repository tests for every `infra/` method of the three modules.
2. Extend `go_parity.rs`: member reads (preferences, consent, support submit refusals) and staff reads (support queue, campaigns, audience) compared Go vs Rust.
3. HTTP tests per operation: success, problem codes, guard and RBAC refusals.

Always: Docker only where it works (RB-1 notes: 01 mini-m4 or 04 lap-m2; a local Postgres on a 557xx port is fine); containers `rb-5-6-*`, removed after. Postgres is migrated with `pnpm --filter api db:migrate` (goose owns the schema, ENG-593), tests read `TEST_DATABASE_URL`. Fill the `#[ignore = "test ticket: …"]` stubs the implementation phases left (`grep -rn 'test ticket:' apps/rust-api/crates/modules`) and the *Tests needed* lines of their Notes before writing new files. A bug in implementation code becomes `pnpm task fix RB-5.6 "<wrong behaviour>" --area rust --test "<file::name>" --expected "…" --actual "…"`; never fix implementation code here; a wrong test is fixed here. Commit `test: <what>`, last line `RB-5.6`; merge `plan/rb-5` (never rebase) before the final gate.

## Acceptance

- [ ] Every operation has an HTTP test and a parity case or a reason in Notes.

## Gates

- [ ] `pnpm --filter rust-api test` (DB suites on, `TEST_DATABASE_URL` set) passes; every remaining ignored test of this scope has a reason or a fix phase.
- [ ] `pnpm check:rust-contract`, `pnpm gates:rust`, `pnpm format:check`.
- [ ] `go_parity` run with `GO_API_PORT` and `RUST_API_PORT` set.
- [ ] Before done: merge `plan/rb-5` and run them again. Bugs open: `pnpm task status <id> blocked` (the fix phases are its blockers), never done.

## Notes

Partial: a coherent part is committed; the rest is left (ticket blocked by fix RB-5.9 and the remaining work below).

Done:

- Repository suites on Postgres for every `infra/` method of files (4 tests), notifications (6) and support (2): `crates/modules/{files,notifications,support}/tests/store.rs`; their ignored repo stubs are removed.
- HTTP suite `crates/app/tests/files_support_notifications_http.rs` (8 tests): 401 guard on every member and staff operation, presign, support submit and screenshot refusals, support queue, detail and close, push tokens, preferences, consent, unsubscribe and webhooks, campaign lifecycle with the moderator refused on `campaign:write`. Wrong guesses in the tests were fixed here (the API answers 400 for `CAMPAIGN_NOT_EDITABLE`, `ALREADY_CLOSED`, validation).
- Postgres: a Homebrew Postgres on its own port (Docker is unusable here), migrated with goose, removed afterwards.

Left:

- `go_parity.rs` extension (member and staff reads): needs the Go API and the Rust API running, not run here.
- Confirm of a stored file or screenshot (needs a live object store).
- Pure unit and job stubs (`grep -rn 'test ticket:' apps/rust-api/crates/modules`), about 70.
- `pnpm check:rust-contract` differs (fix phase RB-5.9 for the files, support and notifications operations; other differences belong to other modules).
- `pnpm --filter rust-api test`: `rb_app` `run_boots_and_shuts_down` (6 s timing) and `appconfig` `router_operations` (order of operations) fail and are outside this ticket's modules.
- closed by coordinator: fix RB-5.9 merged; leftover stubs and go_parity are in RB-5.7

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): waiting for RB-5.9
- 2026-11-08 blocked → done (Nolan)
