---
title: "OXB-15.32 Test: regressions for the P0 and P1 fixes; workspace tests green"
id: OXB-15.32
kind: phase
plan: OXB-15
status: todo
area: test
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-15.1, OXB-15.2, OXB-15.3, OXB-15.4, OXB-15.5, OXB-15.6, OXB-15.7, OXB-15.8, OXB-15.9, OXB-15.10, OXB-15.11, OXB-15.12, OXB-15.13, OXB-15.14, OXB-15.15, OXB-15.16, OXB-15.17, OXB-15.18, OXB-15.19, OXB-15.20, OXB-15.21, OXB-15.22, OXB-15.23, OXB-15.24, OXB-15.25, OXB-15.26, OXB-15.27, OXB-15.28, OXB-15.29, OXB-15.30, OXB-15.31]
specs: [ENG-441]
created: 2026-12-10
updated: 2026-12-10
order: 32
---

# OXB-15.32 Test: regressions for the P0 and P1 fixes; workspace tests green

Plan: [OXB-15](./plan)

## Goal

Each P0 and P1 finding of this plan has a regression test that fails on the old code, and `cargo test --workspace` passes on a freshly migrated `TEST_DATABASE_URL`.

## Spec

ENG-441; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** Tests to write: futures lost-ack placement and pending sweep (OXB-15.1); liquidation episode recovery after an append error (OXB-15.2); cross funding payer and a late funding tick (OXB-15.3); reduce-only double fire and fill margin (OXB-15.4); copy mirroring past an ADL row and close retry (OXB-15.6); detached wallet share and suspension (OXB-15.7); gas top-up not credited and reorg re-mined log (OXB-15.8, anvil); withdrawal gas posted (OXB-15.9); untraded flag (OXB-15.10); denied staff audit in wallet/faucet (OXB-15.12); binary per-book exposure (OXB-15.13); future-dated tick (OXB-15.14); MM restart keys (OXB-15.15); rate limits on futures/binary (OXB-15.16); web: spot ticker scale and lead desk decimal (unit tests).
- **P2** `cargo test --workspace` on a freshly migrated database (2026-12-10, `review/round-2` at `44fa1344`): 980 passed, 0 failed, 163 ignored. 147 of the ignored are generated `#[ignore = "test ticket: …"]` stubs with no ticket id: futures 51, spot 33, wallet 33, faucet 11, apikeys 10, marketdata 3, auth 2, paper 2; most are the HTTP tests of staff and compat operations, so those operations have no test at all. (A stale `TEST_DATABASE_URL` database fails `assets_http` and every `binary_flows` test with `column "withdraw_daily_limit" does not exist`: the suites need `db:migrate` first, which `crates/kernel/testkit/src/lib.rs:2` says but the failure does not.)

## Expected

Tests in `crates/app/tests/` (DB) and module unit tests; each named in the phase that fixed it. The generated `#[ignore = "test ticket: …"]` stubs are either written or each carries the id of a test phase that owns it.

## Files owned

- Create: test files under `apps/rust-api/crates/app/tests/` and module `tests/`, `apps/web/**/*.spec.ts`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).

## Gates

- [ ] `TEST_DATABASE_URL=… cargo test --workspace`
- [ ] `pnpm --filter web test`

## Notes

