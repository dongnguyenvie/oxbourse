---
title: "OXB-7.15 Admin MM kill-switch (XAD-22) and dev seed funding the system:mm member"
id: OXB-7.15
kind: phase
plan: OXB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: dongnguyenvie/oxb-7-15
blocked_by: []
specs: [apps/specs/specs/oxbourse/trading-admin.md]
created: 2026-12-09
updated: "2026-12-09"
order: 15
started: "2026-12-09"
finished: "2026-12-09"
minutes: 15
---

# OXB-7.15 Admin MM kill-switch (XAD-22) and dev seed funding the system:mm member

Plan: [OXB-7](./plan)

## Goal

<!-- One or two sentences: the state of the repo when this phase is done. -->

## Spec

<!-- Rule IDs this phase implements or adds. Code cites them. -->

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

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
- 2026-12-09 in-progress → done (Dong Nguyen) in 15m: adminGetMmBot, adminStartMmBot, adminStopMmBot (kill file, audited, exchange:markets_write); seed funds the MM member via balanced transfer entries from system:mm, verified idempotent on Postgres
