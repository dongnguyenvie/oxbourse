---
title: "OXB-14.41 Market-data module owns its feeds, views, candles and index service"
id: OXB-14.41
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: dongnguyenvie/oxb-14-41
blocked_by: [OXB-14.40, OXB-14.33]
specs: [ENG-580, ENG-583, MKD-12, MKD-29]
created: 2026-12-10
updated: "2026-12-10"
order: 41
started: "2026-12-10"
finished: "2026-12-10"
minutes: 18
---

# OXB-14.41 Market-data module owns its feeds, views, candles and index service

Plan: [OXB-14](./plan)

## Goal

Public market data (depth and ticker views, the spot feeds of MKD-12, spot candles of MKD-29 and the index service of MKD-1..5) lives in `oxb_mod_marketdata`, started by its `Module::background()`; `adapters/spot_marketdata_depth.rs` maps types only (ENG-583).

## Spec

ENG-580, ENG-583 (an adapter starts no task and runs no loop), ENG-584, MKD-1..5, MKD-10..13, MKD-20, MKD-25, MKD-29.

## Files owned

- Create: `apps/rust-api/crates/modules/marketdata/src/app/` files for the views, the feed and candle fold, and the index service (ENG-582 names)
- Create: `apps/rust-api/crates/modules/marketdata_port` (depth snapshot DTO)
- Modify: `apps/rust-api/crates/modules/marketdata/{Cargo.toml,src/lib.rs}`, `apps/rust-api/crates/app/src/marketdata/**` (removed), `apps/rust-api/crates/app/src/index_service.rs` (removed or reduced to the role start), `apps/rust-api/crates/app/src/adapters/spot_marketdata_depth.rs`, `apps/rust-api/crates/app/src/{lib,service,run}.rs`, `apps/rust-api/crates/app/src/modules/marketdata.rs`, `apps/rust-api/crates/modules/spot/src/{lib.rs,app/mod.rs}` (`Depth::feeds` goes: spot asks only for the snapshot)

## Steps

1. Move `crates/app/src/marketdata/{mod,view,candles,service}.rs` and `index_service.rs` into the marketdata module; it reads `evt.spot.<shard>` through `Deps::eventlog` and decodes records with the engine codec (edge of OXB-14.40).
2. The module starts the feeds of its shards in `background()` (or a service function its role calls); drop `Depth::feeds` from spot and `tasks.extend(self.cases.feeds())` from spot's `background()`.
3. Marketdata answers the depth snapshot through `modules/marketdata_port` (create it, ENG-583); `adapters/spot_marketdata_depth.rs` keeps only `snapshot`: map the port's answer to `GetSpotDepth`.

## Acceptance

- [ ] `apps/rust-api/crates/app/src/adapters/spot_marketdata_depth.rs` starts no task and holds no loop (re-check the old lines 80-85 and `keep_feeding`).
- [ ] `apps/rust-api/crates/app/src/marketdata/` is gone; `rg -n "fn run_feed|struct MarketBoard|fn run_index" apps/rust-api/crates/app/src` finds nothing.
- [ ] Frames on `depth.*`, `trades.*`, `ticker.*`, `candles.*`, `index.*` keep the MKD-25 shapes (existing tests pass).

## Gates

- [ ] `pnpm gates:rust`, cargo tests of the crates touched (`oxb_app` and the module); no new tests beyond moving the existing ones (ENG-441).
- [ ] `pnpm lint:spec` 0 duplicates, `pnpm format:check`.

## Notes

From the decision of OXB-14.20 (plan Decisions): `oxb_app` is wiring only.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 18m: market-data feeds, views, candle fold and index service moved into oxb_mod_marketdata (background() starts the spot and perp feeds); marketdata_port carries the depth snapshot; spot_marketdata_depth.rs maps types only; Depth::feeds dropped from spot and futures
