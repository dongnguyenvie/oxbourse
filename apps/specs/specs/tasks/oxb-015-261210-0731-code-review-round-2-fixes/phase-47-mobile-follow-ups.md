---
title: OXB-15.47 Mobile follow-ups
id: OXB-15.47
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-47
blocked_by: [OXB-15.44]
specs: [XUI-30]
created: 2026-12-10
updated: "2026-12-10"
order: 47
started: "2026-12-10"
finished: "2026-12-10"
minutes: 24
---

# OXB-15.47 Mobile follow-ups

Plan: [OXB-15](./plan)

## Goal

The leftovers of OXB-15.44 are fixed at 375 and 390 px in EN and VI, dark and light.

## Spec

XUI-13 (opening book, one mode badge), XUI-30 (shared card list, select labels, chart axis).

## Files owned

- Create: `apps/web/app/shared/components/mobile-card-list.vue`,
  `apps/web/app/features/binary/binary-book.ts`, `mockups/oxbourse/screenshots-oxb-15-47/`.
- Modify: the wallet balances and withdrawals, binary order list, account bar, store, types and
  `use-binary-account`, futures positions table and open orders, spot order tabs and order form,
  `candle-chart.vue`, EN / VI locales, `mobile-layout.test.mjs`, `trading-web.md`.

## Steps

1. Spot form: type and time in force stack when two columns would be under 12rem each.
2. Chart: the volume series has no axis tag or price line; on its overlay scale the tag was not
   moved out of the way of the price tags.
3. Binary: without a remembered choice the screen opens on the real book when its `binary` or
   `funding` wallet holds USDT, else paper; one mode badge and a "Switch to …" button, both shown
   once the book is decided.
4. `MobileCardList` draws the card rows of every wide list.

## Acceptance

- [x] "Good till cancelled" shows in full; no sideways scroll on wallet, binary, spot, futures at
      375 / 390 px, EN / VI, dark / light.
- [x] No volume tag on the chart's price axis.
- [x] A member with real funds opens binary on Live; a switch is remembered across a reload.
- [x] Wallet, binary, futures and spot card lists use the shared component.
- [x] Before / after screenshots in `mockups/oxbourse/screenshots-oxb-15-47/`.

## Gates

- [x] `pnpm gates:web`, `pnpm check:api:web`, `pnpm --filter web test`, `pnpm lint:spec`, `pnpm check:docs`.

## Notes

"The book the member uses" is read from the real balances, not from order history: a member who
stakes on paper without ever touching the switch, and has real USDT in `binary` or `funding`, now
opens on Live.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 24m: mobile follow-ups: select label, chart axis, binary opening book, shared card list
