---
title: OXB-3.6 Reconciliation job and ledger metrics
id: OXB-3.6
kind: phase
plan: OXB-3
status: todo
area: rust
model: opus
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-3.3]
specs: [LED-50, WAL-27, OBS-3]
created: 2026-12-09
updated: 2026-12-09
order: 6
---

# OXB-3.6 Reconciliation job and ledger metrics

Plan: [OXB-3](./plan)

## Goal

Hourly and on-demand reconciliation records runs and drift, raises the metric and an admin alert.

## Spec

LED-50, WAL-27, OBS-3; rules not yet specified are written into the spec in the same commit (ENG-531).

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
