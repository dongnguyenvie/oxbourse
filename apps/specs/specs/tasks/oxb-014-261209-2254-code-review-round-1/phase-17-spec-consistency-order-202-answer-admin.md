---
title: "OXB-14.17 Spec consistency: order 202 answer, admin ledger operations, tags, list names, layout"
id: OXB-14.17
kind: phase
plan: OXB-14
status: done
area: spec
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-17
blocked_by: [OXB-14.6, OXB-14.8]
specs: [XAP-1, XAP-5, XAD-33, XAD-34, ENG-58, ENG-62, ENG-64, ENG-580]
created: 2026-12-09
updated: "2026-12-10"
order: 17
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-14.17 Spec consistency: order 202 answer, admin ledger operations, tags, list names, layout

Plan: [OXB-14](./plan)

## Goal

The spec says one thing where it now says two, and names the operations and crate groups the code has.

## Spec

XAP-1, XAP-5, XAD-33, XAD-34, ENG-58, ENG-62, ENG-64, ENG-580; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** XAP-5 (`apps/specs/specs/oxbourse/trading-api.md:20`) says 202 `ORDER_PENDING`; SPT-14 (`apps/specs/specs/oxbourse/spot.md:31`) and the code (`place_spot_order.rs:63`) answer 202 with the pending order; `ORDER_PENDING` exists nowhere.
- **P2** The nine admin ledger operations (`adminLedgerBalances` … `adminRejectLedgerAdjustment`, e.g. `apps/rust-api/crates/modules/ledger/src/http/admin_ledger_balances.rs:52`) are named only in an OXB-3 phase file, not in XAD-33/34 (ENG-531).
- **P3** admin publishes five tags (`admin-users`, `admin-accounts`, `admin-audit`, `admin-metrics`, `admin-auth`, e.g. `apps/rust-api/crates/modules/admin/src/http/admin_users.rs:131`) where ENG-58 says one per module: record the exception or merge.
- **P3** ENG-64 "lists are plural nouns" vs `listBalances`, `listSpotOpenOrders`, `listApiKeys`, `listAssets` written into SPT-8, LED-32, WAL-7, XAP-6: decide and fix one side (owner decision, see review.md).
- **P3** XAP-1 (`trading-api.md:16`) omits the `apikeys` tag.
- **P3** ENG-580 lists only `bins/{api,worker,cli}` and "no other top-level crate group"; the repo has 11 bins and `crates/engines`; `docs/rust-api-architecture.md:65` puts adapters in `crates/app/src/adapters/` while ENG-583 says `app/src/modules/<consumer>.rs`.

## Expected

Spec text matches the code (or a phase is opened for the code); `pnpm lint:spec` 0 duplicates.

## Files owned

- Modify: `apps/specs/specs/oxbourse/{trading-api,trading-admin,engineering}.md`, `docs/rust-api-architecture.md`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).
- [ ] Finding 4 no longer holds (re-check its file:line).
- [ ] Finding 5 no longer holds (re-check its file:line).
- [ ] Finding 6 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:spec` (`pnpm lint:spec` 0 duplicates)
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: Spec text aligned: XAP-5 202 pending order, XAP-1 apikeys, XAD-33/34 admin ledger ops, ENG-58 admin tag exception, ENG-64 list<Plural>, ENG-580 bins/engines, docs adapters path
