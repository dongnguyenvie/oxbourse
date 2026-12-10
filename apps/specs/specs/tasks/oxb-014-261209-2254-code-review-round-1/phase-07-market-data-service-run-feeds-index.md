---
title: "OXB-14.7 Market-data service: run feeds, index, candles and streams"
id: OXB-14.7
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-7
blocked_by: []
specs: [MKD-2, MKD-4, MKD-10, MKD-11, MKD-20, OSS-10]
created: 2026-12-09
updated: "2026-12-09"
order: 7
started: "2026-12-09"
finished: "2026-12-09"
minutes: 0
---

# OXB-14.7 Market-data service: run feeds, index, candles and streams

Plan: [OXB-14](./plan)

## Goal

The `marketdata` service runs the feeds (or the replay feed), publishes the index on its grid, folds index ticks and spot trades into candles, and sends the `index.*` and `candles.*` streams.

## Spec

MKD-2, MKD-4, MKD-10, MKD-11, MKD-20, OSS-10; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/app/src/service.rs:77-81` dispatches only Matching, LedgerWriter and MmBot; `Service::Marketdata` falls into `_ => stop.await`. Nothing calls `oxb_infra_index::service::run` or `MarketdataModule::writer()` (`apps/rust-api/crates/modules/marketdata/src/lib.rs:41`), nothing reads `MARKET_FEED` (`docker-compose.yml:96`), and the OXB-4.6 phase note says "Not wired". So the market-maker bot never quotes (`apps/rust-api/crates/app/src/mm_bot/mod.rs:168-187`), `GET /v1/candles` is empty and the spot chart is blank.

## Expected

A `marketdata` runner in the service dispatch (and in the single binary) wired from typed config; the OXB-4 rules hold end to end.

## Files owned

- Modify: `apps/rust-api/crates/app/src/service.rs`, `apps/rust-api/crates/app/src/single.rs`, `apps/rust-api/crates/modules/marketdata/src/lib.rs`, `apps/rust-api/crates/kernel/config/src/groups.rs` (`MARKET_FEED` group only)
- Create: `apps/rust-api/crates/app/src/marketdata/service.rs`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 0m: Master already wires the marketdata service (index_service, feeds registry, index candles, index.* stream). Added what was left: MARKET_FEED=replay (MARKET_REPLAY_FILE/SPEED/LOOP, wall-clock stamped, looped), candles.<symbol>.<interval> frames from the fold (record_index_tick returns the candles), compose mounts the fixture. Spot trades are not folded into market candles: the engine event carries ticks/lots without a timestamp, and converting needs the spot market config; left for a follow-up.
