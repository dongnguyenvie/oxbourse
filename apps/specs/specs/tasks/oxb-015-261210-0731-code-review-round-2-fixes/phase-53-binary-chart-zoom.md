---
title: OXB-15.53 Binary chart zoom
id: OXB-15.53
kind: phase
plan: OXB-15
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: fix/oxb-15-54
blocked_by: []
specs: [MKD-10, MKD-11, MKD-30, XUI-3]
created: 2026-12-10
updated: "2026-12-11"
order: 53
started: "2026-12-10"
finished: "2026-12-11"
minutes: 34
---

# OXB-15.53 Binary chart zoom

Plan: [OXB-15](./plan)

## Goal

The binary chart shows short, readable candles fitted to the round length.

## Spec

MKD-10 gains the 15s interval; XUI-3 says how the chart is framed.

## Files owned

- Create: the `marketdata_candles_15s` migration, `features/chart/chart-zoom.ts`,
  `features/chart/time-markers.ts`, `apps/web/tests/binary-chart.test.mjs`
- Modify: marketdata intervals, realtime stream names, `candle-chart.vue`, the binary view, the
  demo video seed

## Steps

1. Add `15s` to the candle intervals (module, stream names, table constraint).
2. Binary screen: 15s candles for 1m rounds, 1m for 5m, newest 40-60 in view, lock and settle lines.

## Acceptance

- [x] At 390 px and desktop, dark and light, candles are readable and new ones scroll in.

## Gates

- [x] `pnpm gates:web`, `pnpm check:api:web`, `pnpm gates:rust`, marketdata, realtime and candle tests.

## Notes

15s candles exist from the deploy on: the chart fills over the first ten minutes.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-11 in-progress → done (Dong Nguyen) in 34m: 15s index candles; binary chart zoomed to 40-60 candles with lock and settle lines; checked at 390 px and desktop, dark and light
