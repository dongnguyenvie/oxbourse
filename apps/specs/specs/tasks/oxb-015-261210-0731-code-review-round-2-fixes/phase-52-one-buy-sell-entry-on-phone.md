---
title: OXB-15.52 One Buy/Sell entry on phone trade pages
id: OXB-15.52
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: fix/oxb-15-52
blocked_by: []
specs: [XUI-10, XUI-15, XUI-33]
created: 2026-12-10
updated: "2026-12-10"
order: 52
started: "2026-12-10"
finished: "2026-12-10"
minutes: 17
---

# OXB-15.52 One Buy/Sell entry on phone trade pages

Plan: [OXB-15](./plan)

## Goal

On a phone the spot and futures trade screens have one Buy / Sell entry, the pinned bar, which opens
the order form in a bottom sheet; tablet and desktop keep the inline form and no bar.

## Spec

XUI-33 (new), XUI-10, XUI-15.

## Files owned

- Create: `apps/web/app/shared/components/trade-order-sheet.vue`,
  `apps/web/app/shared/utils/phone-layout.ts`, `apps/web/tests/trade-order-sheet.test.mjs`,
  `mockups/oxbourse/screenshots-oxb-15-52/`.
- Modify: the spot and futures trade views, `shared/ui/select/SelectContent.vue`, `trading-web.md`.

## Steps

1. XUI-33 in the spec; `TradeOrderSheet` moves the one form into a bottom sheet on a phone.
2. Both screens' bars open the sheet on their side.

## Acceptance

- [x] At 390 px the form is not on the page; each bar button opens it with that side selected.
- [x] The sheet traps focus, closes on Escape and swipe down, returns focus, keeps what was typed.
- [x] At 800 and 1280 px the form is inline and there is no bar.
- [x] Before / after screenshots at 390 px.

## Gates

- [x] `pnpm gates:web`, `pnpm check:api:web`, `pnpm --filter web test`, `pnpm lint:spec`, `pnpm check:docs`

## Notes

Checked in Chrome at 390, 800 and 1280 px against a local stack (not on a real iPhone, so the
safe-area inset was not seen on hardware). The form's selects opened under the sheet's overlay,
because the form mounts before the sheet: `SelectContent` now sits on `--z-popover`.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 17m: One Buy/Sell entry on phones: order form in a bottom sheet (XUI-33).
