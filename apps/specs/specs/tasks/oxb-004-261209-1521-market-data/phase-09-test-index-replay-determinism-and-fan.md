---
title: "OXB-4.9 Test: index replay determinism and fan-out load test"
id: OXB-4.9
kind: phase
plan: OXB-4
status: todo
area: test
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-4.2, OXB-4.3, OXB-4.4, OXB-4.5, OXB-4.6, OXB-4.7, OXB-4.8]
specs: [MKD-22, EXC-22]
created: 2026-12-09
updated: 2026-12-09
order: 9
---

# OXB-4.9 Test: index replay determinism and fan-out load test

Plan: [OXB-4](./plan)

## Goal

Replay gives identical index ticks; the load test meets MKD-22 or records the gap.

## Spec

MKD-22, EXC-22; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- [ ] <!-- fast checks only: the gate command of the area (pnpm gates:<area>); pnpm format:check (markdown is formatted by hand); no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
