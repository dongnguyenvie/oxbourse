---
title: "OXB-14.12 Web spot market: depth resync on symbol switch, live last price, spread"
id: OXB-14.12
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
specs: [XUI-4, XUI-8, MKD-12, ENG-140]
created: 2026-12-09
updated: "2026-12-09"
order: 12
started: "2026-12-09"
finished: "2026-12-09"
minutes: 2
---

# OXB-14.12 Web spot market: depth resync on symbol switch, live last price, spread

Plan: [OXB-14](./plan)

## Goal

The book recovers when the market changes during a snapshot load, the header price follows `ticker.<symbol>`, and the spread row shows a spread.

## Spec

XUI-4, XUI-8, MKD-12, ENG-140; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P1** `apps/web/app/features/spot-market/composables/use-depth-book.ts:47-56`: switching symbol while a snapshot loads makes `start()`'s `resync()` return at `if (loading) return;`, then the old request returns at `if (forSymbol !== symbol.value) return;` without resyncing: `ready` stays false and `onDiff` buffers every diff without bound.
- **P1** `apps/web/app/views/app/trade/spot/[symbol]/view.vue:73-76,120` loads markets once and shows `market.lastPrice`; nothing subscribes to `ticker.<symbol>` (only generated code mentions it), so the price and the price prefill go stale (XUI-4, XUI-8).
- **P2** `apps/web/app/features/spot-market/components/order-book-panel.vue:91` labels `asks[0].price / bids[0].price` as "Spread".
- **P2** `view.vue:160,165` `bg-success text-white` (ENG-140); `apps/web/app/features/spot-market/decimal.ts:2` duplicates core `decimalsOf`.
- **P3** grouping buttons at `order-book-panel.vue:55` show the selection by colour only (no `aria-pressed`).

## Expected

A stale snapshot starts a resync for the current symbol (and the buffer is capped); a ticker composable feeds the header; spread = best ask − best bid.

## Files owned

- Modify: `apps/web/app/features/spot-market/composables/use-depth-book.ts`, `apps/web/app/features/spot-market/components/order-book-panel.vue`, `apps/web/app/features/spot-market/decimal.ts`, `apps/web/app/views/app/trade/spot/[symbol]/view.vue`
- Create: `apps/web/app/features/spot-market/composables/use-ticker.ts`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).
- [ ] Finding 4 no longer holds (re-check its file:line).
- [ ] Finding 5 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:web`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 2m: fixed
