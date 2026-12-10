---
title: "OXB-15.33 Candles: separate index and spot-trade candle streams on the server; web drops the volume filter"
id: OXB-15.33
kind: phase
plan: OXB-15
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-33
blocked_by: []
specs: [MKD-25, XUI-23]
created: 2026-12-10
updated: "2026-12-10"
order: 33
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-15.33 Candles: separate index and spot-trade candle streams on the server; web drops the volume filter

Plan: [OXB-15](./plan)

## Goal

The server publishes index candles and spot-trade candles as separate streams, so the futures chart subscribes to the stream it needs, and the web client's volume filter that tells them apart (added in OXB-15.18) is removed.

## Spec

MKD-6, MKD-13, MKD-20, MKD-25, MKD-29, MKD-30, XUI-2, XUI-23.

## Files owned

- Modify: `crates/infra/realtime/src/streams.rs`, `crates/modules/marketdata/src/app/index_service.rs`, the realtime operation's description, `apps/web/app/features/chart/**`, `market-data.md`, `trading-web.md`

## Steps

1. Index candles publish on `candles.index.<symbol>.<interval>`; trade candles keep `candles.<symbol>.<interval>`.
2. The chart picks the stream by its kind (spot: market; binary and futures: index); the volume filter goes.

## Acceptance

- [x] The running service sends index candles on their own stream and none on the trade stream.
- [x] The web has no volume filter.

## Gates

- [x] `pnpm gates:rust`, `pnpm gates:web`, `pnpm check:api:web`, `pnpm lint:spec`, `pnpm --filter web test`
- [x] On Postgres: `oxb_app` unit tests, `marketdata_candles`, `spot_candles`, `realtime_flows`, the marketdata and realtime crates

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m
