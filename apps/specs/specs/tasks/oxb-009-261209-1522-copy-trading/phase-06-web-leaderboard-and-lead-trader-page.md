---
title: "OXB-9.6 Web: leaderboard and lead trader page"
id: OXB-9.6
kind: phase
plan: OXB-9
status: done
area: web
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-6
blocked_by: [OXB-9.5]
specs: [CPY-41]
created: 2026-12-09
updated: "2026-12-09"
order: 6
started: "2026-12-09"
finished: "2026-12-09"
minutes: 8
---

# OXB-9.6 Web: leaderboard and lead trader page

Plan: [OXB-9](./plan)

## Goal

Public pages render.

## Spec

CPY-41; rules not yet specified are written into the spec in the same commit (ENG-531).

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
- 2026-12-09 in-progress → done (Dong Nguyen) in 8m: Leaderboard (/app/copy) and lead trader page (/app/copy/:portfolioId) on the Orval copytrading client, EN+VI, XUI-18 in trading-web.md; outside the stub's owned files: orval.config.ts, routes.ts, nav-icons.ts, nuxt.config.ts, en/vi.json, trading-web.md, nav item Copy. Follow button left for OXB-9.7.
