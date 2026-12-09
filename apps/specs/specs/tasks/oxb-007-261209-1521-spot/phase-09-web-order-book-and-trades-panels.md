---
title: "OXB-7.9 Web: order book and trades panels"
id: OXB-7.9
kind: phase
plan: OXB-7
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-9
blocked_by: [OXB-7.6]
specs: [XUI-4, XUI-8]
created: 2026-12-09
updated: "2026-12-09"
order: 9
started: "2026-12-09"
finished: "2026-12-09"
minutes: 3
---

# OXB-7.9 Web: order book and trades panels

Plan: [OXB-7](./plan)

## Goal

Depth and trades render live.

## Spec

XUI-4, XUI-8; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/web/app/features/spot-market/**` (types, decimal, depth-sync, store, `use-depth-book`, `use-recent-trades`, `order-book-panel.vue`, `recent-trades-panel.vue`, barrel)
- Modify: `apps/web/app/core/api/realtime.ts` (`subscribeStreams`, `RealtimeEventOf` for stream names), `apps/web/i18n/locales/{en,vi}.json` (`spotMarket`)

## Steps

1. <!-- generator commands first where one covers it, then hand edits -->

## Acceptance

- [ ] <!-- checkable result -->

## Gates

- [ ] <!-- fast checks only: `pnpm gates:web`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

No REST depth snapshot operation exists yet (OXB-7.6 left it), so `OrderBookPanel` takes a `loadSnapshot` prop; the spot screen view must wire it once the operation is in the contract. The OXB-4 chart and `useRealtimeStream` are not on plan/oxb-4 yet; the panels use `useRealtimeEvent` plus the new `subscribeStreams`. Frames carry ticks and lots, so panels take `scale { tickSize, lotSize }`. No page or route is added (the spot screen is not in a phase's files). Colour-blind toggle is stored per browser.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 3m: Order book (grouping, depth bars, colour-blind toggle) and recent trades panels with MKD-12 sync, subscribeStreams, EN/VI keys
