---
title: OXB-15.49 Smooth order book and live panels
id: OXB-15.49
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-49
blocked_by: [OXB-15.47]
specs: [TRW-1]
created: 2026-12-10
updated: "2026-12-10"
order: 49
started: "2026-12-10"
finished: "2026-12-10"
minutes: 12
---

# OXB-15.49 Smooth order book and live panels

Plan: [OXB-15](./plan)

## Goal

The order book and the other live panels of the trade screens stay still while the market maker requotes.

## Spec

XUI-31 (new), XUI-8, MKD-25.

## Files owned

- Create: `apps/web/app/shared/utils/frame-throttle.ts`, `apps/web/app/shared/composables/use-throttled-ref.ts`, `apps/web/app/features/spot-market/{live-book,book-ladder,trade-list}.ts`, `components/order-book-row.vue`, `apps/web/tests/live-book.test.mjs`
- Modify: the spot-market panels and composables, `candle-chart.vue`, `binary-round-panel.vue`, `use-futures-live.ts`, the spot and futures trade views

## Steps

1. Throttle redraws to 10 a second; fixed 12-row ladder with a stable depth scale and change highlight.
2. Keep the last data over a resync or reconnect (book, trades, chart).
3. Fixed header price decimals and width; fixed height for trades and round cards.

## Acceptance

- [x] A burst of depth diffs draws at most 10 times a second (`live-book.test.mjs`).
- [x] Each side of the book always has 12 rows (`live-book.test.mjs`).
- [ ] Before/after measurement and recording against a quoting market maker: skipped, see Notes.

## Gates

- [x] `pnpm gates:web`, `pnpm check:api:web`, `pnpm --filter web test`, `pnpm lint:spec`

## Notes

Found in the code: the row count followed the book (the market maker's new-first requote moves a side
between 5 and 10 levels, shifting everything below), each depth bar was scaled to its own side's
total (every bar moved on every diff), a resync swapped the book for a shorter skeleton, a reconnect
emptied the trades list and covered the chart, and header prices dropped trailing zeros. Rows were
already keyed by price and the chart already used `update` for live candles.

Not done, by the owner's "test by risk, push fast" rule: no local stack, so no render-count or
layout-shift measurement and no recording under `mockups/oxbourse/screenshots-oxb-15-49/`; the
change has not been watched in a browser.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 12m: Shipped XUI-31; gates and web tests pass. Browser measurement and recording skipped (owner: test by risk, push fast).
