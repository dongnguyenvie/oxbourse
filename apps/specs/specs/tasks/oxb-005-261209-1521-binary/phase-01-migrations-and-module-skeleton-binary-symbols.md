---
title: "OXB-5.1 Migrations and module skeleton: binary symbols, rounds, orders"
id: OXB-5.1
kind: phase
plan: OXB-5
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-1
blocked_by: [OXB-3.1]
specs: [BIN-1]
created: 2026-12-09
updated: "2026-12-09"
order: 1
started: "2026-12-09"
finished: "2026-12-09"
minutes: 2
---

# OXB-5.1 Migrations and module skeleton: binary symbols, rounds, orders

Plan: [OXB-5](./plan)

## Goal

Tables and module crates generated, symbols seeded.

## Spec

BIN-1; rules not yet specified are written into the spec in the same commit (ENG-531).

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
- 2026-12-09 in-progress → done (Dong Nguyen) in 2m: binary module skeleton, migration with symbols/rounds/orders tables and 4 seeded symbols, BIN-18 spec, user-data registry entry
