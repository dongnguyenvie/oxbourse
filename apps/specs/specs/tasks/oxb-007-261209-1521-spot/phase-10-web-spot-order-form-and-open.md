---
title: "OXB-7.10 Web: spot order form and open orders and history tabs"
id: OXB-7.10
kind: phase
plan: OXB-7
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-10
blocked_by: [OXB-7.5]
specs: [XUI-4, XUI-7]
created: 2026-12-09
updated: "2026-12-09"
order: 10
started: "2026-12-09"
finished: "2026-12-09"
minutes: 9
---

# OXB-7.10 Web: spot order form and open orders and history tabs

Plan: [OXB-7](./plan)

## Goal

Members trade spot from the screen.

## Spec

XUI-4, XUI-7; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/web/app/features/spot-trade/` (order form, orders and trades tabs, composables, decimal checks), `apps/web/app/pages/app/trade/spot/[symbol].vue`, `apps/web/app/views/app/trade/spot/[symbol]/view.vue`, `apps/rust-api/crates/modules/spot/src/{app,http}/get_spot_depth.rs`, `apps/rust-api/crates/app/src/adapters/spot_marketdata_depth.rs`
- Modify: spot `lib.rs`, `app/mod.rs`, `http/mod.rs`, `adapters/mod.rs`, `modules/spot.rs`, `apps/web/orval.config.ts` (tag `spot`), `routes.ts`, `nuxt.config.ts`, EN and VI locales, `spot.md` (SPT-28), `trading-web.md` (XUI-10)

## Steps

1. Merge task/oxb-7-9, task/oxb-4-8 (chart), task/oxb-7-4 and master; resolve realtime.ts (both stream helpers kept) and the locale files.
2. `getSpotDepth` (`pnpm gen rust:operation`), the `Depth` port, the `SpotDepth` adapter that runs the marketdata feeds as spot background tasks; regenerate the contract and Orval (`spot` tag).
3. `pnpm gen web:feature spot-trade`, `pnpm gen web:page app/trade/spot/[symbol]`; the form, tabs and view.

## Acceptance

- [x] The page mounts CandleChart, OrderBookPanel (snapshot from getSpotDepth), RecentTradesPanel, the order form and the open orders / history / trades / balances tabs on the mockup grid
- [x] Decimal-safe checks from market filters; EN and VI keys

## Gates

- [x] `pnpm gates:web`
- [x] `pnpm gates:rust`

## Notes

- The route is `/app/trade/spot/:symbol`, not `/trade/spot/:symbol`: the member guard only covers `/app`. Stop orders are spot v2 (SPT-2): the form offers limit and market and says so.
- Nothing publishes the private `orders` / `trades` frames yet, so the tabs also poll every 5 s.
- No link to the page from the app nav or home yet (not in this ticket's files).
- The feed task re-reads `evt.spot.<shard>` from sequence 1 on restart, as `run_feed` does.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 9m: Spot screen at /app/trade/spot/:symbol: chart, book (getSpotDepth snapshot), trades, order form, orders/history/trades/balances tabs; SPT-28, XUI-10
