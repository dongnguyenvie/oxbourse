---
title: OXB-9.5 Stats job and leaderboard operations
id: OXB-9.5
kind: phase
plan: OXB-9
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: oxb-9-5
blocked_by: [OXB-9.1]
specs: [CPY-4, CPY-40]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
finished: "2026-12-09"
minutes: 35
---

# OXB-9.5 Stats job and leaderboard operations

Plan: [OXB-9](./plan)

## Goal

Stats and leaderboard served.

## Spec

CPY-4, CPY-40; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- [ ] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 35m: compute-stats job (5 min), copy_lead_stats and equity tables, listLeaderboard and getLeadTrader (CPY-8, CPY-42, CPY-43); hidden portfolios skipped; AUM/copiers 0 until 9.2 copy wallets; open positions not served (no show-positions setting)
