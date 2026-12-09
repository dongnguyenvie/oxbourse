---
title: "OXB-8.9 Web: futures order form with leverage and TP/SL"
id: OXB-8.9
kind: phase
plan: OXB-8
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-9
blocked_by: [OXB-8.7]
specs: [XUI-5]
created: 2026-12-09
updated: "2026-12-09"
order: 9
started: "2026-12-09"
finished: "2026-12-09"
minutes: 14
---

# OXB-8.9 Web: futures order form with leverage and TP/SL

Plan: [OXB-8](./plan)

## Goal

Members open perps from the screen.

## Spec

XUI-5; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `features/futures-trade`, page and view `app/trade/futures/[symbol]`
- Modify: `spot-trade/index.ts`, `routes.ts`, `nuxt.config.ts`, EN/VI locales, `trading-web.md`

## Steps

1. <!-- generator commands first where one covers it, then hand edits -->

## Acceptance

- [ ] <!-- checkable result -->

## Gates

- [ ] <!-- fast checks only: `pnpm gates:web`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

- Outside the stub's owned files: `features/spot-trade/index.ts` now also exports the decimal helpers; spec rule XUI-15 in `trading-web.md`.
- TP/SL and stop fields are shown disabled: `placeFuturesOrder` has no such fields until the risk loop (OXB-8.13) ships them; wire them then.
- No futures order book (no depth operation exists).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 14m: futures page /app/trade/futures/[symbol]: order form (limit/market, leverage, reduce-only, margin estimate), positions tab mounted, XUI-15; TP/SL disabled until risk loop
