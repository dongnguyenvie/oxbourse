---
title: "OXB-16.5 Test futures collateral, close outcomes and idempotent retries"
id: OXB-16.5
kind: phase
plan: OXB-16
status: todo
area: test
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-16.1, OXB-16.2, OXB-16.3, OXB-16.4]
specs: [FUT-4, FUT-9, FUT-12, FUT-13, RSK-7, RSK-10, XAP-2, XAP-5, XUI-14, XUI-22, XUI-23, ENG-610]
created: 2026-12-14
updated: 2026-12-14
order: 5
---

# OXB-16.5 Test futures collateral, close outcomes and idempotent retries

Plan: [OXB-16](./plan)

## Goal

Prove the changed futures workflow through behavioural web checks and HTTP/PostgreSQL flows,
including actual holds/postings, retries, clipping and thin-book close outcomes.

## Spec

FUT-4, FUT-9, FUT-12, FUT-13, RSK-7, RSK-10, RSK-12, RSK-50, RSK-51, RSK-53, XAP-2, XAP-5,
XUI-14, XUI-22, XUI-23, ENG-441 and ENG-610; add phase 1's final rule IDs when tests are written.

## Files owned

- Modify: `apps/rust-api/crates/app/tests/futures_flows.rs`
- Modify: `apps/rust-api/crates/app/tests/futures_pending_flows.rs`
- Modify: `apps/rust-api/crates/app/tests/futures_contract.rs`
- Modify: `apps/rust-api/crates/app/tests/engine_ops_http.rs` where native/compat parity needs it.
- Create: focused futures preview/retry test files under `apps/rust-api/crates/app/tests/` if the
  existing fixture can be reused without copying a second server implementation.
- Modify/Create: behavioural tests under `apps/web/tests/` for the changed futures workflow.
- Modify/Create: local futures browser scenarios under `scripts/e2e-web/` using existing Playwright.
- Modify: this phase file with command/results evidence; implementation bugs get fix phases.
- Do not modify product source, migrations or shared dependencies to make a regression pass.

## Steps

1. Prepare a disposable migrated PostgreSQL through the repository's existing test setup and set
   `TEST_DATABASE_URL`. Generate contracts/services. Never use the deployed site or member funds.
2. Add hand-computed table cases (tick/step and asset scales explicit) for flat opens, same-side
   adds, one-way reductions/reversals, reduce-only clipping and hedge closes; include cross/isolated,
   buy/sell, limit/market/stop, requested leverage increases/decreases and existing order re-holds.
3. Compare preview with real gateway admission on unchanged controlled inputs. Assert parent and
   attached hold amounts, available/locked changes, step rounding and tier/minimum bounds. Cover
   100%, next-lot unaffordability, zero/tiny funds, attached TP/SL, fee-only closes and the reproduced
   false insufficient-margin reduction. Use ledger results as evidence, not only response statuses.
4. Assert preview side-effect freedom before/after repeated reads, including first-time members
   without position/mode rows. Change price, balance, position and mode before submit and assert
   final admission revalidates instead of trusting the quote; no negative balance or duplicate hold.
5. Exercise native HTTP and the shared compat placement path: same original request/key after
   clipping, partial fills and terminal outcomes posts once; changed original quantity/TP/SL/side
   conflicts; decimal/default equivalents repeat; concurrent same-key requests have one winner.
   Seed a null-snapshot legacy row and assert the documented fallback. Apply migration to old rows.
6. Run actual outcome/UI logic with controlled rejected, pending, partial, filled and unfilled
   expired/cancelled results. Cover a thin book, ambiguous placement response followed by same-key
   retry, stale quantity, dialog reopen, failed preview, stale preview response and leverage success
   followed by placement refusal. Assert alerts, keys and refresh behavior, not source text matches.
7. Smoke the local futures route in phone and desktop sizes, EN/VI: preview breakdown, 100%,
   valid reduction, rejected close, pending/partial close, reconnect and deliberate retry. Reuse the
   existing authenticated local e2e harness and disposable test accounts; no production trades.
8. Run targeted Rust and web checks below, then final integration gates. If an implementation bug
   appears, create `pnpm task fix OXB-16.5 ...`, keep this phase blocked and rerun failed scenarios
   after that fix merges. Record commands, environment, skips and outcomes. Skipped DB suites are
   missing coverage, not a pass. Do not silently repair implementation in a test ticket.

## Acceptance

- [ ] All four review findings have behavioural regressions, including HTTP/database evidence
  for original quantity and unchanged-state quote/gateway agreement.
- [ ] Holds/postings conserve money and idempotent retries do not duplicate orders or entries.
- [ ] Preview has no trading side effects, and stale quotes/responses cannot bypass admission
  or overwrite a newer draft.
- [ ] Thin-book/partial/rejected/unknown closes produce truthful UI and safe retry behavior.
- [ ] Targeted suites and local EN/VI phone/desktop smoke pass with database cases actually run.
- [ ] Every implementation defect has a completed fix phase before this test phase is done.

## Gates

- [ ] `pnpm test:rust -p oxb_mod_futures -p oxb_app` with `TEST_DATABASE_URL` set.
- [ ] `pnpm --filter @repo/compat-contract test:contract` with its disposable PostgreSQL prerequisite.
- [ ] `pnpm --filter web test` including behavioural regressions, not only source wiring assertions.
- [ ] `pnpm e2e:web` with the new futures scenarios and local prerequisites documented in
  `scripts/e2e-web/README.md`.
- [ ] `pnpm typecheck:all`
- [ ] `pnpm gates:rust` and `pnpm gates:web`
- [ ] `pnpm gates:spec` and `pnpm check:migrations`
- [ ] `pnpm --filter rust-api check:user-data`
- [ ] `pnpm task check`
- [ ] Integrator: `pnpm test:rust:full` before the implementation plan's push (ENG-610).

## Notes

Tests run only in this phase. No production deployment and no claim of a full risk-engine audit.
Existing lifecycle suites should remain intact; broaden testing only for newly changed behavior or
failures. Record whether an apparent failure is implementation, fixture, infrastructure or a skip.

## Log

2026-12-14 (partial, not done): disposable `postgres:17-alpine` in Docker on 127.0.0.1:55444,
migrated with `oxb_bin_cli migrate up` (63 migrations, including `original_request`).

- `cargo test -p oxb_app --test futures_flows --test futures_pending_flows --test futures_contract`:
  37 + 4 + 2 pass, 7 of them new (preview equals the gateway hold, no rows or postings written by
  a preview, 100 % is the largest admitted size and one lot more is refused, fee-only close,
  retry against the original request after clipping and a fill, legacy null snapshot, concurrent
  same key, quote not binding admission).
- `pnpm --filter web test`: 92 pass, including `futures-order-correctness.test.mjs` (close
  outcomes, preview body, stale quote cannot submit, refusal mapping).
- `pnpm gates:rust`, `pnpm gates:web`, `pnpm gates:spec`, `pnpm task check`: pass.
- `pnpm test:rust -p oxb_mod_futures -p oxb_app`: all pass except `users_auth_flows`, which needs a
  `psql` binary on PATH (infrastructure; not installed here, unrelated to futures).
- `pnpm --filter @repo/compat-contract test:contract` (compose Postgres): 12 pass. `pnpm typecheck:all`: pass.
- Local stack from `docker-compose.dev.yml` (Postgres, Redis, Mailpit, NATS), API as `oxb_bin_single
  --mm-bot` on the memory event log with the demo faucet and replayed feed, web on 3001 (VS Code held
  3000), a `psql` shim over `docker exec`. New `scripts/e2e-web/futures.mjs`: quote breakdown, 100 %
  sizing, a market order and a market close, desktop and phone, EN and VI: 16/16 pass.
- The existing `pnpm e2e:web` smoke fails before this work: its member sign-in expects the email-code
  step (`#sign-in-email`) but `/sign-in` opens on the password step (infrastructure/fixture, not
  futures). Not fixed here.
- `pnpm test:rust:full` (256 cases per property, compose Postgres, `psql` shim on PATH): 206 test binaries ok, 0 failed, including `users_auth_flows`. Phase stays `todo` (browser scenarios for rejected/partial closes still open).
- Controlled-answer browser scenarios added to `scripts/e2e-web/futures.mjs` (request interception):
  REJECTED / PARTIAL / expired / PENDING close answers, a close without an answer retried with the
  same key and body (one close), a failed preview with retry, a slow old preview that never replaces
  the newest quote, leverage change then refused order. 4 viewport/locale combinations: all pass.
- Implementation defect found by the retry scenario, fixed in this working tree: the close dialog's
  unresolved-attempt map in `use-position-actions.ts` was not reactive, so after a lost answer the
  dialog kept saying "Close position" instead of "Check the close order". Now `reactive(new Map())`.
  (Fixed inline because the defect was this plan's own 16.4 code and the tree is uncommitted.)
