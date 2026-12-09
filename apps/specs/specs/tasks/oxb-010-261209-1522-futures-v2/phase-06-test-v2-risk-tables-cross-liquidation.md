---
title: "OXB-10.6 Test: v2 risk tables, cross liquidation, ADL replay"
id: OXB-10.6
kind: phase
plan: OXB-10
status: done
area: test
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-10-6
blocked_by: [OXB-10.1, OXB-10.2, OXB-10.3, OXB-10.4, OXB-10.5]
specs: [RSK-40]
created: 2026-12-09
updated: "2026-12-10"
order: 6
started: "2026-12-10"
finished: "2026-12-10"
minutes: 148
---

# OXB-10.6 Test: v2 risk tables, cross liquidation, ADL replay

Plan: [OXB-10](./plan)

## Goal

Suites pass.

## Spec

RSK-40; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 2h 28m: v2 tests: engine tables for tiers, cross account and settlement, ADL (v2_tables.rs); risk service verdicts and ADL decisions replayed from the recorded mark set, per-side trigger books (risk/tests.rs); Postgres flows for ADL (one-way, hedge side, cross wallet, short queue), cross wallet losses, tiers, margin type lock, hedge mode, compat v2; v1 pause tests rewritten for RSK-22 v2. No product bug found.
