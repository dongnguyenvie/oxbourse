---
title: OXB-3.7 Partition maintenance job
id: OXB-3.7
kind: phase
plan: OXB-3
status: blocked
area: rust
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-3.1]
specs: [LED-40]
created: 2026-12-09
updated: "2026-12-09"
order: 7
---

# OXB-3.7 Partition maintenance job

Plan: [OXB-3](./plan)

## Goal

A schedule keeps three months of partitions ahead.

## Spec

LED-40; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- 2026-12-09 todo → blocked: Ticket is an unfilled stub (empty Files owned, Steps, Acceptance, Gates) and blocked_by OXB-3.1 has not landed on plan/oxb-3 (no ledger migrations/module). Needs the coordinator to fill the ticket and merge OXB-3.1.
