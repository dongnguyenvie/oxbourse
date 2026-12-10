---
title: "OXB-15.39 Fix empty market selector, price and chart on the Trade page"
id: OXB-15.39
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-15-trade-empty
blocked_by: []
specs: [XUI-2, XUI-4]
created: 2026-12-10
updated: "2026-12-10"
order: 39
started: "2026-12-10"
finished: "2026-12-10"
minutes: 2
---

# OXB-15.39 Fix empty market selector, price and chart on the Trade page

Plan: [OXB-15](./plan)

## Goal

The Trade page of a fresh deployment names its market, shows a price and draws a chart before any spot trade exists.

## Spec

XUI-2, XUI-4, XUI-8, MKD-11, MKD-25.

## Files owned

- Create: `apps/web/app/shared/utils/with-selected.ts`, `apps/web/app/features/chart/chart-history.ts`, `apps/web/app/features/spot-market/composables/use-index-price.ts`, `apps/web/tests/spot-trade-screen.test.mjs`
- Modify: `apps/web/app/features/chart/**`, the spot and futures trade views, `i18n/locales/{en,vi}.json`, `trading-web.md`

## Steps

1. One keyed list in the market selector (spot and futures): reka-ui unregisters options by value, so the separate fallback item took the loaded item's label with it.
2. The spot chart falls back to index candles while the market has none, and switches back on the first trade candle.
3. The spot header shows the index price while the market has no last price.

## Acceptance

- [x] Selector, price and chart show on a fresh database with the market maker and replay feed.
- [x] After the first fill the header shows the last price and the chart the trade candles, without a reload.

## Gates

- [x] `pnpm gates:web`, `pnpm check:api:web`, `pnpm lint:spec`, `pnpm --filter web test`
- [ ] `pnpm gates:rust`: every step passes but `cargo deny`, which fails on RUSTSEC-2026-0665..0668 (`lettre` 0.11.25) already on the base commit; no Rust changed here

## Notes

- Not a contract break: the API answers matched the web callers. `lastPrice` was `null` and market candles empty because the market maker only quotes, so nothing had traded.
- Left for deployment: `ENGINE_SHARDS` defaults to the spot symbols only, so a deployment that does not add `BTCUSDTPERP` and `ETHUSDTPERP` has no perp book, mark or futures orders (the live demo and `docker-compose.yml` do not).

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen): branch task/oxb-15-trade-empty
- 2026-12-10 in-progress → done (Dong Nguyen) in 2m: gates:rust stops at cargo deny (lettre advisories, pre-existing)
