---
title: "OXB-4.8 Web: chart component on lightweight-charts with realtime candles"
id: OXB-4.8
kind: phase
plan: OXB-4
status: done
area: web
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-4-8
blocked_by: [OXB-4.6, OXB-4.7]
specs: [XUI-2, XUI-8]
created: 2026-12-09
updated: "2026-12-09"
order: 8
started: "2026-12-09"
finished: "2026-12-09"
minutes: 7
---

# OXB-4.8 Web: chart component on lightweight-charts with realtime candles

Plan: [OXB-4](./plan)

## Goal

A reusable chart feature renders history and live candles.

## Spec

XUI-2, XUI-8; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/web/app/features/chart/**` (types, api, `useCandleFeed`, `useChartColors`, `CandleChart`), `chart` keys in `en.json` / `vi.json`.
- Modify: `apps/web/app/core/api/realtime.ts` (`useRealtimeStream`), `apps/web/orval.config.ts` (`marketdata` tag), `apps/web/package.json` + `pnpm-lock.yaml` (`lightweight-charts` 5.3.0), `THIRD_PARTY.md`, `apps/specs/specs/oxbourse/trading-web.md` (XUI-2).

## Steps

1. `pnpm gen web:feature chart`; add the `marketdata` tag to Orval and regenerate.
2. `useRealtimeStream`: counted public-stream subscriptions, resent after each open.
3. `useCandleFeed`: history, live candles, refetch on reconnect; `CandleChart` with interval switcher, theme colours, i18n EN/VI.

## Acceptance

- [x] History loads from `candles` and the open candle updates from `candles.<symbol>.<interval>`.
- [x] Symbol/interval change moves the subscription; reconnect refetches (XUI-8).
- [x] Attribution kept; EN and VI keys.

## Gates

- [x] `pnpm gates:web`; plan branch merged and gates run again.

## Notes

- The candle frame's `data` shape is not fixed by OXB-4.7 (no publisher yet); the chart assumes the REST candle shape `{ time, open, high, low, close, volume }` (written into XUI-2). The candles publisher must send that.
- The interval list lives in `features/chart/chart-types.ts`, not `packages/core` (a core enum needs a Rust mirror, outside this ticket).
- The stream needs a socket: `startRealtime` runs only while signed in until OXB-4.10 (anonymous public sockets).
- `pnpm install` showed a failing `prepare` script (hook install) in this worktree; unrelated.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 7m: CandleChart on lightweight-charts: candles history, live candles stream, EN/VI, theme colours
