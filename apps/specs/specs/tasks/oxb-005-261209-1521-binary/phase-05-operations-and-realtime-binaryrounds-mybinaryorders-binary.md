---
title: "OXB-5.5 Operations and realtime: binaryRounds, myBinaryOrders, binary.round, binary.order"
id: OXB-5.5
kind: phase
plan: OXB-5
status: in-progress
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-5
blocked_by: [OXB-5.4]
specs: [BIN-16, XAP-20, XAP-21]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
started_at: "2026-12-09T11:38:04.144Z"
---

# OXB-5.5 Operations and realtime: binaryRounds, myBinaryOrders, binary.round, binary.order

Plan: [OXB-5](./plan)

## Goal

Operations in openapi.yaml and realtime events published.

## Spec

BIN-16, XAP-20, XAP-21; rules not yet specified are written into the spec in the same commit (ENG-531).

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
