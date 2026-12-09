---
title: "RB-4.7 Tests B: staff sign-in flows, TOTP, audit, metrics jobs"
id: RB-4.7
kind: phase
plan: RB-4
status: done
area: test
model: sonnet
brainstorm: no
priority: P1
owner: Nolan
branch: task/rb-4-7
blocked_by: [RB-4.1, RB-4.2, RB-4.3, RB-4.4, RB-4.5]
specs: [ADM-1, ADM-40]
created: 2026-11-07
updated: "2026-11-08"
order: 7
started: "2026-11-08"
finished: "2026-11-08"
minutes: 15
---

# RB-4.7 Tests B: staff sign-in flows, TOTP, audit, metrics jobs

Plan: [RB-4](./plan)

## Goal

Staff flows (password → TOTP setup / confirm / verify, recovery code, lockout, refresh, sign-out, disabled account) and the metrics jobs and audit rows behave like Go on the Rust app.

## Spec

ADM-1..7, ADM-40..46, ACC-80..86; ENG-588.

## Files owned

- Create: `apps/rust-api/crates/app/tests/admin_flows.rs`
- Modify: test stubs in `crates/modules/admin/**`

## Operations, tables, jobs, events

- Jobs: `admin.metrics.daily`, `admin.metrics.backfill`.
- Audit actions of RB-4.1 / RB-4.2 / RB-4.5.

## Steps

1. Flows on the booted app (memory drivers, Postgres): sign-in with a Go-hashed password, TOTP with a computed code, replayed step refused, recovery code once, lockout after the Go count, disabled account refused on the next request.
2. Metrics: seed rows, run `admin.metrics.daily` through the memory queue, compare `daily_metrics` with the Go keys; backfill only when empty.
3. Audit rows written in the same transaction as the action (rollback leaves none).

Always: Docker only where it works (RB-1 notes: 01 mini-m4 or 04 lap-m2; a local Postgres on a 557xx port is fine); containers `rb-4-7-*`, removed after. Postgres is migrated with `pnpm --filter api db:migrate` (goose owns the schema, ENG-593), tests read `TEST_DATABASE_URL`. Fill the `#[ignore = "test ticket: …"]` stubs the implementation phases left (`grep -rn 'test ticket:' apps/rust-api/crates/modules`) and the *Tests needed* lines of their Notes before writing new files. A bug in implementation code becomes `pnpm task fix RB-4.7 "<wrong behaviour>" --area rust --test "<file::name>" --expected "…" --actual "…"`; never fix implementation code here; a wrong test is fixed here. Commit `test: <what>`, last line `RB-4.7`; merge `plan/rb-4` (never rebase) before the final gate.

## Acceptance

- [ ] Every flow and job above has a test or a fix phase.

## Gates

- [ ] `pnpm --filter rust-api test` (DB suites on, `TEST_DATABASE_URL` set) passes; every remaining ignored test of this scope has a reason or a fix phase.
- [ ] `pnpm check:rust-contract`, `pnpm gates:rust`, `pnpm format:check`.
- [ ] Before done: merge `plan/rb-4` and run them again. Bugs open: `pnpm task status <id> blocked` (the fix phases are its blockers), never done.

## Notes


## Log

- 2026-11-08 todo → in-progress (Nolan)
- 2026-11-08 in-progress → done (Nolan) in 15m: admin_flows.rs on Postgres: Go-hashed password sign-in through TOTP to an authorized call, audit row rolls back with its transaction and ips are hashed, refused create writes no audit row, metrics daily/backfill/initial backfill/failing source against daily_metrics. Sign-in, TOTP replay, recovery, lockout, disabled account already covered by admin_http.rs (RB-4.6).
