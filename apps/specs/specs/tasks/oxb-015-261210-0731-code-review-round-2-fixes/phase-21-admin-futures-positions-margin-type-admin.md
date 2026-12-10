---
title: "OXB-15.21 Admin: futures positions margin type, admin error copy, binary/faucet/markets pages"
id: OXB-15.21
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-21
blocked_by: [OXB-15.20]
specs: [XAD-22, XAD-32, ENG-96, ENG-97, ENG-431]
created: 2026-12-10
updated: "2026-12-10"
order: 21
started: "2026-12-10"
finished: "2026-12-10"
minutes: 13
---

# OXB-15.21 Admin: futures positions margin type, admin error copy, binary/faucet/markets pages

Plan: [OXB-15](./plan)

## Goal

The admin console shows cross positions as cross, explains validation refusals, and its binary, faucet and market pages show correct numbers and errors.

## Spec

XAD-22, XAD-32, ENG-96, ENG-97, ENG-431; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/modules/futures/src/app/admin_futures_positions.rs:69-70` never calls `.with_margin_type`; the member path does (`list_futures_positions.rs:58`): the admin table shows cross positions as isolated with a liquidation price (XAD-32).
- **P2** `VALIDATION_FAILED` / `INVALID_REQUEST` have no copy in `admin.errors` or `errors`: a bad faucet grant amount, a duplicate asset code or chain, `maxStake < minStake` all show "Something went wrong" (ENG-96/97).
- **P2** `apps/web/app/features/binary-admin/composables/use-binary-admin.ts:38-102` shares one `failure` ref across three parallel loads (a later success clears an earlier error); round prices go through `Number()` (`apps/web/app/views/admin/binary/view.vue:223,226`); faucet totals fall back to scale 0 when the asset read fails (`apps/web/app/views/admin/faucet/view.vue:31`, 10^6× too large for USDT); the faucet pause switch has no confirmation and its error renders in the grant form; `use-risk-markets.ts` / `use-admin-markets.ts` call member services whose `listAssets` hides disabled assets (ENG-431); hedge positions give duplicate row keys (`positions-tab.vue:74`); the MM bot kill switch (XAD-22) has no UI.
- **P3** `TODO: spec reference` in `apps/web/app/pages/admin/futures-risk.vue:5` and `apps/web/app/pages/admin/markets.vue:5` (ENG-514).

## Expected

Margin type on the admin path; admin copy for the two codes; one failure per load; decimal strings, not `Number()`; asset scale required before totals render; confirm on pause; admin services; `(symbol, side)` keys; the kill switch UI; spec ids on the pages.

## Files owned

- Modify: `apps/rust-api/crates/modules/futures/src/app/admin_futures_positions.rs`, `apps/web/app/features/*admin*/**`, `apps/web/app/views/admin/{binary,faucet,futures-risk,markets}/**`, `apps/web/app/pages/admin/{futures-risk,markets}.vue`, `apps/web/i18n/locales/{en,vi}.json` (admin keys)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).
- [x] Finding 4 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm format:check`
- [x] `pnpm --filter web check-types`
- [x] `pnpm check:api:web`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 13m: admin positions show their margin type; admin copy for VALIDATION_FAILED/INVALID_REQUEST; per-load failures, string prices, faucet scale + pause confirm, adminSpotMarkets/adminFuturesMarkets, per-side keys, MM bot kill switch UI; XAD-35. gates:rust, gates:web, check:api:web, lint:spec ok; oxb_app DB suites 138 passed, 1 ignored; web tests 27.
