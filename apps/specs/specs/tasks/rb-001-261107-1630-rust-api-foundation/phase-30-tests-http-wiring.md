---
title: "RB-1.30 Tests B: http, wiring, appconfig, realtime hub"
id: RB-1.30
kind: phase
plan: RB-1
status: done
area: test
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-30
blocked_by: [RB-1.19, RB-1.26, RB-1.28, RB-1.32]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 30
started: "2026-11-07"
rerun: yes
minutes: 19
finished: "2026-11-07"
---

# RB-1.30 Tests B: http, wiring, appconfig, realtime hub

Plan: [RB-1](./plan)

## Goal

Real tests for `rb_kernel_http`, `rb_app`, `rb_mod_appconfig` and `rb_infra_realtime`: axum `oneshot` tests of the problem+json shapes (422 `VALIDATION_FAILED` with fields, 404/405, panic to 500, request id, CORS), `/healthz` and `/readyz` (200/503 with DB and cache checks, 503 while draining); wiring boot in `single` and `cluster` with the refusals; shutdown order; `appStatus`, `legalDocumentVersions`, `legalDocument` against a migrated and seeded database, responses compared with the Go API's for the same data; the realtime hub (axum test WebSocket: auth subprotocol, ping re-check, per-member cap, close codes 1001/4001/4008/4029, slow reader drop, fan-out across two hubs on shared pubsub).

## Spec

RB-1.2 rules (ENG-580..599); ENG-441, ENG-442, ENG-565. Read the plan *Overview*, *Design* and *Decisions* only, then the crates you test.

## Files owned

- Modify: tests in `apps/rust-api/crates/kernel/http/**`, `crates/app/**`, `crates/modules/appconfig/**`, `crates/infra/realtime/**`, `crates/kernel/testkit/**` (app boot for tests, builders).

## Steps

1. Postgres container, goose migrations, and the Go seed (`pnpm --filter api seed`) for appconfig data; start the Go API only if the comparison needs it (run it on a free port, compare JSON of the three operations, stop it).
2. Fill every stub; `testkit` provides the booted app used by the HTTP tests.

Test phase rules: this phase writes and runs real tests (the owner's rule: tests come last, in test tickets). Fill the `#[ignore = "test ticket: ..."]` stubs in your crates (remove the attribute when the test passes; keep it with the reason if a scenario truly cannot run here). Docker is allowed here on 01 mini-m4 or 04 lap-m2 only: name your containers `rb1-<phase>-*` and use ports 55400+ (A: 554xx, B: 555xx, C: 556xx) so parallel phases never collide; stop and remove them at the end. Postgres schema comes from the Go goose migrations (`pnpm --filter api db:migrate` with your DATABASE_URL). A bug in implementation code is not fixed silently: `pnpm task fix RB-1.30 "<wrong behaviour>" --area rust` (cheapest model, file and expected result named), the phase ends `blocked` with the list, unless the fix is a one-line obvious change (then fix it and note it). Commit on `task/rb-1-30` (`test: <what>`, last line `RB-1.30`), merge `origin/plan/rb-1` (never rebase) before the final gate. Pin any new library exact in `[workspace.dependencies]`, widely used in production only (testcontainers is allowed; prefer plain `docker run` scripts if simpler). `Cargo.lock` conflicts: take plan's side and let cargo normalise.

## Acceptance

- [ ] Every stub of the listed crates passes or has a stated reason; Go and Rust answers for the three operations are equal on the same data.

## Gates

- [ ] `pnpm --filter rust-api test` (scoped to the listed crates), `pnpm gates:rust`, `pnpm format:check`. Work left: `pnpm task status RB-1.30 blocked`, never done.

## Notes

- RB-1.32 is merged: rerun go_parity (go_and_rust_answer_the_same) against the Go API and Postgres, add a unit test for the enum 422 shape (query and path), and finish the phase. Non-enum query/path errors keep serde text with location 'query'/'path' and the 'validation failed' detail; compare with the Go wording too. (from RB-1.32)

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → blocked (Nolan): waiting for RB-1.32
- 2026-11-07 blocked → done (Nolan): Real tests for rb_kernel_http (problem+json, healthz/readyz, context, extract, openapi, server), rb_app (boot single/cluster, refusals, shutdown order, run test with SIGTERM, worker role), rb_mod_appconfig (fakes, PgStore in a rolled-back tx), rb_infra_realtime (real WebSocket hub), and a Go-vs-Rust parity test (byte-identical success bodies on a seeded DB; 422 wording filed as RB-1.32). rb_kernel_testkit has no code, so no tests.
