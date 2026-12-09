---
title: OXB-8.7 Native futures operations and private streams
id: OXB-8.7
kind: phase
plan: OXB-8
status: in-progress
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-7
blocked_by: [OXB-8.4, OXB-8.5, OXB-8.6]
specs: [XAP-1, XAP-20]
created: 2026-12-09
updated: "2026-12-09"
order: 7
started: "2026-12-09"
started_at: "2026-12-09T12:01:59.241Z"
---

# OXB-8.7 Native futures operations and private streams

Plan: [OXB-8](./plan)

## Goal

Positions, leverage, margin and orders via the native API.

## Spec

XAP-1, XAP-20; rules not yet specified are written into the spec in the same commit (ENG-531).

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
