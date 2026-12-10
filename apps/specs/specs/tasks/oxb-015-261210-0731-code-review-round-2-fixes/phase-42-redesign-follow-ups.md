---
title: OXB-15.42 Redesign follow-ups
id: OXB-15.42
kind: phase
plan: OXB-15
status: in-progress
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-42
blocked_by: [OXB-15.40]
specs: [SPT-31, FUT-24, XUI-29, XUI-10, XUI-15]
created: 2026-12-10
updated: "2026-12-10"
order: 42
started: "2026-12-10"
started_at: "2026-12-10T10:56:43.734Z"
---

# OXB-15.42 Redesign follow-ups

Plan: [OXB-15](./plan)

## Goal

The follow-ups OXB-15.40 left are done: the public market lists carry 24h figures without a
session, both trade headers show them, the futures screen has a market picker like spot's, and the
mail templates wear the oxbourse palette and name.

## Spec

SPT-31, FUT-24 (`stats24h` on `listSpotMarkets` / `listFuturesMarkets`), XUI-29 (where the web
shows them), XUI-10, XUI-15, web-shell *Home*.

## Files owned

- Create: `apps/rust-api/crates/app/tests/market_stats_http.rs`, two `*_trades_created_at_index`
  migrations, `apps/web/app/shared/{components/market-stats-24h.vue,utils/change-pct.ts}`,
  `apps/web/app/features/futures-trade/components/perp-market-picker.vue`,
  `apps/web/tests/market-stats.test.mjs`.
- Modify: the market list use cases, queries and bodies of `oxb_mod_spot` and `oxb_mod_futures`;
  the spot and futures trade views, the market list composables and rows; EN / VI locales; the
  specs above; `packages/email`.

## Steps

1. Contract test first (fails on the missing `stats24h`), then the queries and an index on
   `created_at` of both trade tables.
2. Web: Home rows and ticker strip read `stats24h`; the lists are read again every 15 s.
3. Trade headers (24h change, high, low, volume) and the futures market picker.
4. Email theme and copy.

## Acceptance

- [x] `GET /v1/spot/markets` and `/v1/futures/markets` answer `stats24h` with no token (`market_stats_http.rs`).
- [x] Both trade headers show 24h high, low and volume next to the last price.
- [x] The futures picker lists last price, mark price and 24h change.
- [x] No old palette or old product name left in `packages/email`.

## Gates

- [x] `pnpm gates:web`, `pnpm check:api:web`, `pnpm lint:spec`, `pnpm check:docs`, `pnpm --filter web test`.
- [ ] `pnpm gates:rust`: every step passes except `check:deny` (see Notes).

## Notes

`check:deny` fails on RUSTSEC-2026-0665..0669 against `lettre 0.11.25`, already in the lockfile
before this phase; the upgrade is its own change.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
