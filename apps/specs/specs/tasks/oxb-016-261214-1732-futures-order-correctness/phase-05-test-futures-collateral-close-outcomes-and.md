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
