---
title: "OXB-8.10 Web: positions tab, liquidation price, close and margin dialogs"
id: OXB-8.10
kind: phase
plan: OXB-8
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-10
blocked_by: [OXB-8.7]
specs: [XUI-5]
created: 2026-12-09
updated: "2026-12-09"
order: 10
started: "2026-12-09"
finished: "2026-12-09"
minutes: 4
---

# OXB-8.10 Web: positions tab, liquidation price, close and margin dialogs

Plan: [OXB-8](./plan)

## Goal

Members manage positions.

## Spec

XUI-5; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create:
- Modify:

## Steps

1. <!-- generator commands first where one covers it, then hand edits -->

## Acceptance

- [ ] <!-- checkable result -->

## Gates

- [ ] <!-- fast checks only: `pnpm gates:web`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 4m: features/futures-positions: positions table with liquidation price, close-at-market and add/remove margin dialogs, EN/VI, XUI-14; futures tag added to orval

- Not wired into a screen: the futures page and view belong to OXB-8.9; mount `FuturesPositionsTable` (props: `state` from `useFuturesPositions()`, `symbol`, `settleCode`, `settleScale`, `availableMinor` of the futures wallet, `signedIn`) from `~/features/futures-positions`.
- Outside the owned files: `apps/web/orval.config.ts` (added the `futures` member tag; OXB-8.9 needs the same line), spec rule XUI-14 (trading-web.md; 8.9 should not reuse the id), i18n namespace `futuresPositions`.
