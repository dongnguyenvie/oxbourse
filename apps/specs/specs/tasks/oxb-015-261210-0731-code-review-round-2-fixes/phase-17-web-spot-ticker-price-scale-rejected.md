---
title: "OXB-15.17 Web spot: ticker price scale, rejected orders"
id: OXB-15.17
kind: phase
plan: OXB-15
status: done
area: web
model: haiku
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-17
blocked_by: []
specs: [XUI-4, XUI-7, MKD-25]
created: 2026-12-10
updated: "2026-12-10"
order: 17
started: "2026-12-10"
finished: "2026-12-10"
minutes: 2
---

# OXB-15.17 Web spot: ticker price scale, rejected orders

Plan: [OXB-15](./plan)

## Goal

The spot header and price prefill show the real price, and an engine-rejected order shows its reason instead of the success toast.

## Spec

XUI-4, XUI-7, MKD-25; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/modules/marketdata/src/app/view.rs:84-100` sends `ticker.last` in ticks; `apps/web/app/features/spot-market/composables/use-ticker.ts:19` stores it as a decimal and `apps/web/app/views/app/trade/spot/[symbol]/view.vue:57-59,117` shows it and pre-fills the price (`spot-order-form.vue:91-96`): 65000 at tick 0.01 shows `6500000` and a limit can be pre-filled at 100× the price. `use-recent-trades.ts:34` already scales with `scaleCount(…, tickSize)`.
- **P2** `placeSpotOrder` answers 200 with `status: REJECTED` and `rejectReason`, but `apps/web/app/features/spot-trade/components/spot-order-form.vue:114-122` toasts "Order sent." for any order (XUI-4).

## Expected

Scale `last` by the market's tick size; show `rejectReason` copy (EN and VI) for a rejected order.

## Files owned

- Modify: `apps/web/app/features/spot-market/composables/use-ticker.ts`, `apps/web/app/views/app/trade/spot/[symbol]/view.vue`, `apps/web/app/features/spot-trade/components/spot-order-form.vue`, `apps/web/i18n/locales/{en,vi}.json` (spot keys)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm --filter web check-types`
- [ ] `pnpm check:api:web`
- [ ] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 2m: Ticker last scaled by tickSize (XUI-7, MKD-25); REJECTED spot answers show rejectReason copy (XUI-10, SPT-12); EN/VI keys added; no web test runner exists, so the regression is checked by the pure scaleCount run and check-types
