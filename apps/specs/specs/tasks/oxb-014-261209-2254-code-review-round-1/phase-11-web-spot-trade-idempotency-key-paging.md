---
title: "OXB-14.11 Web spot trade: idempotency key, paging poll, generated types, fee asset"
id: OXB-14.11
kind: phase
plan: OXB-14
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-11
blocked_by: []
specs: [XAP-2, XUI-7, XUI-10, SPT-8, EXC-12, ENG-131]
created: 2026-12-09
updated: "2026-12-09"
order: 11
started: "2026-12-09"
finished: "2026-12-09"
minutes: 2
---

# OXB-14.11 Web spot trade: idempotency key, paging poll, generated types, fee asset

Plan: [OXB-14](./plan)

## Goal

The order form can be retried after any refusal, load-more pages survive the poll, and the feature uses core money helpers and generated types.

## Spec

XAP-2, XUI-7, XUI-10, SPT-8, EXC-12, ENG-131; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P1** `apps/web/app/features/spot-trade/composables/use-place-spot-order.ts:19-56` renews the Idempotency-Key only after success or `reset()`; `spot-order-form.vue` does not call `reset()` on price / quantity / spend / TIF edits (`:165,190,202,213`). After an engine-rejected order (row stored), editing and resubmitting sends the old key with a new body → `IDEMPOTENCY_CONFLICT` (`apps/rust-api/crates/modules/spot/src/app/place_spot_order.rs:173`) until side/type/market changes.
- **P1** `apps/web/app/features/spot-trade/composables/use-spot-orders.ts:64-66` replaces open/history/trades with page one every 5 s (`:120`), throwing away "load more" pages (XUI-10); the function is `more`, ENG-433 says `loadMore`.
- **P2** `apps/web/app/features/spot-trade/decimal.ts` re-implements core `fromDisplay`/`toDisplay` and `decimalsOf`; `order-validation.ts:29` hand-checks the tick where core has `isOnTick` (EXC-12, ENG-104).
- **P2** `apps/web/app/features/spot-trade/spot-trade-types.ts:6-8` declares `OrderSide`/`OrderKind`/`OrderTif`; `use-place-spot-order.ts:47` casts to the generated type (ENG-131, ENG-230).
- **P2** `apps/web/app/features/spot-trade/components/spot-orders-tabs.vue:221` shows `tr.fee` without `feeAssetId` (SPT-8).
- **P2** `spot-order-form.vue:139-140,264` use `bg-success text-white` instead of the `*-foreground` tokens (ENG-140, XUI-7).
- **P3** each cancel button reads just "Cancel" (no order in its accessible name); `apps/web/app/pages/app/trade/spot/[symbol].vue:5` has `TODO: spec reference` (ENG-460, should cite XUI-10); `spot-trade-types.ts:28` names the wrong i18n path.

## Expected

New key whenever the draft changes or a conflict is shown; poll refreshes the loaded window; core helpers and generated enums; fee with its asset; token colours; named cancel buttons.

## Files owned

- Modify: `apps/web/app/features/spot-trade/**`, `apps/web/app/pages/app/trade/spot/[symbol].vue`, `apps/web/i18n/locales/{en,vi}.json` (spotTrade keys only)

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
- [ ] Finding 7 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:web`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 2m: fixed; no web test runner (ENG-441), regression tests belong to OXB-14.31
