---
title: OXB-7.16 Private order/trade/balance realtime frames for spot tabs and nav link to the spot screen
id: OXB-7.16
kind: phase
plan: OXB-7
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-16
blocked_by: []
specs: [SPT-1, SPT-4, EXC-22, XAP-30]
created: 2026-12-09
updated: "2026-12-09"
order: 16
started: "2026-12-09"
finished: "2026-12-09"
minutes: 0
---

# OXB-7.16 Private order/trade/balance realtime frames for spot tabs and nav link to the spot screen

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

- [ ] <!-- fast checks only: `pnpm gates:web`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 0m: Spot projector sends private orders/trades/balances frames to the member (SPT-29, SpotNotify); spot tabs reload on them; Trade nav item to the spot screen (XUI-11)
