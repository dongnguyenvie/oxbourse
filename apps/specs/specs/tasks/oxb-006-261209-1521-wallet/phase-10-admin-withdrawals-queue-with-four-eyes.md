---
title: "OXB-6.10 Admin: withdrawals queue with four-eyes"
id: OXB-6.10
kind: phase
plan: OXB-6
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-10
blocked_by: [OXB-6.5]
specs: [XAD-30]
created: 2026-12-09
updated: "2026-12-09"
order: 10
started: "2026-12-09"
finished: "2026-12-09"
minutes: 0
---

# OXB-6.10 Admin: withdrawals queue with four-eyes

Plan: [OXB-6](./plan)

## Goal

Staff approve or reject withdrawals.

## Spec

XAD-30; rules not yet specified are written into the spec in the same commit (ENG-531).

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
- 2026-12-09 in-progress → done (Dong Nguyen) in 0m: Admin /admin/withdrawals: status filter, approve, reject with reason, four-eyes awaiting-second state; admin-wallet Orval tag, nav, EN/VI. Touched orval.config.ts, routes, nav-icons, nuxt.config beyond the stub.
