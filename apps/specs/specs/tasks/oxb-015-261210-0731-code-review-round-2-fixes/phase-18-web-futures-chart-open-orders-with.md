---
title: "OXB-15.18 Web futures: chart, open orders with cancel, nav link, live mark, order errors"
id: OXB-15.18
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-18
blocked_by: [OXB-15.17]
specs: [XUI-4, XUI-5, XUI-8, MKD-30, XAP-2, ENG-96]
created: 2026-12-10
updated: "2026-12-10"
order: 18
started: "2026-12-10"
finished: "2026-12-10"
minutes: 6
---

# OXB-15.18 Web futures: chart, open orders with cancel, nav link, live mark, order errors

Plan: [OXB-15](./plan)

## Goal

The futures page shows a chart, lists and cancels open orders, is reachable from the app nav, updates mark price and wallet live, and shows every refusal with its own copy.

## Spec

XUI-4, XUI-5, XUI-8, MKD-30, XAP-2, ENG-96; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/web/app/views/app/trade/futures/[symbol]/view.vue:125` asks `kind:'market'` candles of `BTCUSDTPERP`, but the perp feed starts with `candles: None` (`apps/rust-api/crates/modules/marketdata/src/app/books.rs:61-64`): the chart is always empty. MKD-30: use the index candles of the perp's underlying.
- **P1** Nothing outside the generated client calls `listFuturesOpenOrders`, `cancelFuturesOrder`, `cancelAllFuturesOrders`: LIMIT, STOP and TP/SL orders lock margin with no control, while mode-change errors tell the member to "cancel your open orders".
- **P1** `apps/web/app/core/navigation/routes.ts:130-140` `APP_NAV` links spot and binary only: the futures page is reachable only by URL (demo video, ENG-385).
- **P2** `apps/web/app/features/futures-trade/components/futures-order-form.vue:146-162` toasts success for a `REJECTED` order; `use-place-perp-order.ts:25-93` has no body fingerprint and no renewal on `IDEMPOTENCY_CONFLICT` (the pattern OXB-14.11 fixed for spot, XAP-2); `LEVERAGE_TOO_HIGH`, `NO_MARK_PRICE`, `WOULD_IMMEDIATELY_TRIGGER`, `MARKET_REDUCE_ONLY` have no copy; nothing subscribes to `mark.<sym>`, so mark/last price and the futures wallet after close or a margin change never update (XUI-8).

## Expected

Index candles of the underlying on the chart; an open-orders tab with cancel and cancel-all like spot; a nav entry; the spot idempotency pattern; copy for every futures code (EN, VI); live mark and wallet refresh.

## Files owned

- Modify: `apps/web/app/views/app/trade/futures/[symbol]/view.vue`, `apps/web/app/features/futures-trade/**`, `apps/web/app/core/navigation/routes.ts`, `apps/web/i18n/locales/{en,vi}.json` (futures and nav keys)
- Create: `apps/web/app/features/futures-trade/components/futures-open-orders.vue` (`pnpm gen` component)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).
- [x] Finding 4 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm --filter web check-types`
- [x] `pnpm check:api:web`
- [x] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 6m: Futures chart draws the underlying's index candles, open-orders tab with cancel / cancel all, Futures nav entry, spot idempotency pattern, rejected toast, EN/VI error copy, live mark/last/wallet (XUI-23). Tests: apps/web/tests/futures-screen.test.mjs (pnpm --filter web test), 8 fail before, 8 pass after. No Rust or contract change.
