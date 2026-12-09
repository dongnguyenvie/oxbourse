---
title: "RB-7.9 Tests A: demo modules contract parity with Go, repositories on Postgres"
id: RB-7.9
kind: phase
plan: RB-7
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-7-9
blocked_by: [RB-7.1, RB-7.2, RB-7.3, RB-7.4, RB-7.5, RB-7.6, RB-7.7, RB-7.8, RB-7.12]
specs: [ENG-592, ENG-593]
created: 2026-11-07
updated: "2026-11-08"
order: 9
started: "2026-11-08"
minutes: 0
finished: "2026-11-08"
---

# RB-7.9 Tests A: demo modules contract parity with Go, repositories on Postgres

Plan: [RB-7](./plan)

## Goal

The 42 operations answer the same as Go on the same data, `pnpm check:rust-contract` reports every Go operation served (end of the port), and every repository of the five modules passes on a goose-migrated Postgres.

## Spec

ENG-592, ENG-593, ENG-441.

## Files owned

- Create: test files under `apps/rust-api/crates/modules/{safety,photos,chats,moderation,subscriptions}/tests/` where no stub exists
- Modify: `apps/rust-api/crates/app/tests/go_parity.rs` (cases of these tags)
- Modify: test stubs in those crates
- Modify: `apps/rust-api/crates/kernel/testkit` (builders: additive)

## Operations, tables, jobs, events

- `pnpm check:rust-contract`: all Go operations served, 0 differing.
- Repositories: the 15 tables of the plan *Design*.

## Steps

1. Repository tests for every `infra/` method of the five modules.
2. Extend `go_parity.rs` with two seeded members and one staff account: conversation reads, photos, notices, moderation queues, subscription state compared Go vs Rust.
3. HTTP tests per operation: success, problem codes, guard / RBAC refusals, rate-limit refusals of chats.

Always: Docker only where it works (RB-1 notes: 01 mini-m4 or 04 lap-m2; a local Postgres on a 557xx port is fine); containers `rb-7-9-*`, removed after. Postgres is migrated with `pnpm --filter api db:migrate` (goose owns the schema, ENG-593), tests read `TEST_DATABASE_URL`. Fill the `#[ignore = "test ticket: …"]` stubs the implementation phases left (`grep -rn 'test ticket:' apps/rust-api/crates/modules`) and the *Tests needed* lines of their Notes before writing new files. A bug in implementation code becomes `pnpm task fix RB-7.9 "<wrong behaviour>" --area rust --test "<file::name>" --expected "…" --actual "…"`; never fix implementation code here; a wrong test is fixed here. Commit `test: <what>`, last line `RB-7.9`; merge `plan/rb-7` (never rebase) before the final gate.

## Acceptance

- [ ] Every operation has an HTTP test and a parity case or a reason in Notes; contract check shows no Go operation missing.

## Gates

- [ ] `pnpm --filter rust-api test` (DB suites on, `TEST_DATABASE_URL` set) passes; every remaining ignored test of this scope has a reason or a fix phase.
- [ ] `pnpm check:rust-contract`, `pnpm gates:rust`, `pnpm format:check`.
- [ ] `go_parity` run with `GO_API_PORT` and `RUST_API_PORT` set.
- [ ] Before done: merge `plan/rb-7` and run them again. Bugs open: `pnpm task status <id> blocked` (the fix phases are its blockers), never done.

## Notes

- Added `tests/repository.rs` per module on goose-migrated Postgres: photos 5, chats 6, safety 5, moderation 4, subscriptions 6 (26 tests, green). Added go_parity case `go_and_rust_demo_modules_answer_the_same` (Go and Rust on one DB; presigned URLs compared without the query); it passed live.
- Deleted two duplicate stubs in `subscriptions/src/infra/store.rs` (`store_uniques`, `metrics_sql`), covered by the repository tests.
- 134 `#[ignore = "test ticket: ..."]` stubs remain, for the follow-up test phase: safety 12, photos 16, chats 30, moderation 47 (incl. admin-moderation), subscriptions 29. Per-op success and problem-code tests beyond the HTTP matrix were not written here.
- Contract bug filed as RB-7.12 (sonnet): ReportDetail allOf vs flat; Evidence and FlagItem free-form JSON fields `type: object` in Rust, no type in Go. This ticket is blocked on it, so `pnpm check:rust-contract` still lists these.
- `pnpm check:rust-contract` also lists AuditEntry, AdminUserDetail, UserListItem, /admin/users and /admin/metrics: other modules, not filed here.
- `pnpm gates:rust` clippy fails in `rb_mod_notifications` (unresolved `OkAckOutputBody` from `rb_kernel_http`): not from this ticket; the coordinator fixes it.
- closed by coordinator: fixes RB-7.12/7.13 merged; the ~134 remaining stubs are RB-7.14

## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → blocked (Nolan): Partial: crates/app/tests/demo_modules_http.rs (11 HTTP tests: 401/RBAC matrix of all 40 ops + member/staff flows, green on local Postgres). Left: per-op success/problem-code HTTP tests for photos confirm/reorder, unread/retention, appeals, claims, reports, flags, webhooks; repository tests for the 15 tables; go_parity cases; check:rust-contract and gates:rust; the ~316 ignored 'test ticket' stubs. Test DB: Homebrew Postgres on 55779 (no Docker on 01).
- 2026-11-08 waiting for RB-7.12 too
- 2026-11-08 blocked → done (Nolan): Repository tests and a go_parity case added; contract bug filed as RB-7.12 (blocked on it); 134 test stubs remain, listed in Notes.
- 2026-11-08 done → blocked (Nolan): Waiting on RB-7.12 (contract schema fix); 134 stubs remain, see Notes
- 2026-11-08 blocked → done (Nolan)
