---
title: OXB-8.5 Liquidation and insurance fund
id: OXB-8.5
kind: phase
plan: OXB-8
status: todo
area: rust
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-8.2, OXB-8.3, OXB-8.4]
specs: [RSK-20, RSK-21, RSK-22, RSK-23]
created: 2026-12-09
updated: 2026-12-09
order: 5
---

# OXB-8.5 Liquidation and insurance fund

Plan: [OXB-8](./plan)

## Goal

Positions at ratio ≥ 1 are liquidated in a fixed order.

## Spec

RSK-20, RSK-21, RSK-22, RSK-23; rules not yet specified are written into the spec in the same commit (ENG-531).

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
