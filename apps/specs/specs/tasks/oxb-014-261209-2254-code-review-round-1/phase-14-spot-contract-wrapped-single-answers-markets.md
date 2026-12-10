---
title: "OXB-14.14 Spot contract: wrapped single answers, markets list, unknown-symbol code, one busy check"
id: OXB-14.14
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: oxb-14-14
blocked_by: [OXB-14.1, OXB-14.6, OXB-14.8, OXB-14.11, OXB-14.12]
specs: [ENG-58, ENG-60, ENG-61, SPT-8, SPT-28, XAD-21]
created: 2026-12-09
updated: "2026-12-10"
order: 14
started: "2026-12-10"
finished: "2026-12-10"
minutes: 43
---

# OXB-14.14 Spot contract: wrapped single answers, markets list, unknown-symbol code, one busy check

Plan: [OXB-14](./plan)

## Goal

Spot and candles operations follow ENG-58/60/61, unknown symbols answer one code, and the engine-busy rule has one implementation.

## Spec

ENG-58, ENG-60, ENG-61, SPT-8, SPT-28, XAD-21; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P2** `apps/rust-api/crates/modules/spot/src/http/list_spot_markets.rs:65-68`: `ListSpotMarketsOutputBody { data }` without `pageInfo` (ENG-60 "no generic `{ data }`", ENG-61 reserves `data` for pages).
- **P2** single answers unwrapped: `get_spot_order.rs:30`, `place_spot_order.rs:62`, `cancel_spot_order.rs:32` (`SpotOrderBody`), `admin_halt_spot_market.rs:30`, `admin_create_spot_market.rs:73` (`SpotMarketBody`), `admin_get_mm_bot.rs:70` (`MmBotBody`) (ENG-60).
- **P3** `apps/rust-api/crates/modules/spot/src/app/get_spot_depth.rs:27` answers `not_found` while `gateway.rs:54` answers `UNKNOWN_SYMBOL` for the same condition (SPT-28 vs XAD-21).
- **P2** `apps/rust-api/crates/app/src/matching/shard.rs:95` `engine_busy` is used only by a test; production computes it twice (`apps/rust-api/crates/app/src/adapters/spot_matching.rs:222-226`, `apps/rust-api/crates/modules/spot/src/app/gateway.rs:82-90`).
- **P3** `apps/rust-api/crates/modules/marketdata/src/http/candles.rs:53` `operation_id = "candles"` is not verb-noun (ENG-58).

## Expected

`{ markets }`, `{ order }`, `{ market }`, `{ mmBot }` wrappers; `UNKNOWN_SYMBOL` everywhere (SPT-28 updated); one busy check; `listCandles` (or the ENG-64 convention OXB-14.17 settles); web callers follow.

## Files owned

- Modify: `apps/rust-api/crates/modules/spot/src/http/**`, `apps/rust-api/crates/modules/spot/src/app/{gateway,get_spot_depth}.rs`, `apps/rust-api/crates/app/src/adapters/spot_matching.rs`, `apps/rust-api/crates/app/src/matching/shard.rs`, `apps/rust-api/crates/modules/marketdata/src/http/candles.rs`, `apps/specs/specs/oxbourse/spot.md`, `apps/specs/specs/oxbourse/market-data.md`, web callers in `apps/web/app/features/{spot-trade,spot-market,chart,admin-markets}`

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

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 43m: wrappers {order}/{market}/{mmBot}/{markets}, UNKNOWN_SYMBOL depth, Matching::busy via engine_busy, listCandles; SPT-30
