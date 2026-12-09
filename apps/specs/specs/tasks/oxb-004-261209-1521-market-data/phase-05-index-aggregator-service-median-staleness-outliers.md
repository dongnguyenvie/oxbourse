---
title: "OXB-4.5 Index aggregator service: median, staleness, outliers, degraded flag, index events"
id: OXB-4.5
kind: phase
plan: OXB-4
status: todo
area: rust
model: opus
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-4.1]
specs: [MKD-2, MKD-3, MKD-4]
created: 2026-12-09
updated: 2026-12-09
order: 5
---

# OXB-4.5 Index aggregator service: median, staleness, outliers, degraded flag, index events

Plan: [OXB-4](./plan)

## Goal

Index ticks published on the log every 250 ms and deterministic on replay.

## Spec

MKD-2, MKD-3, MKD-4; rules not yet specified are written into the spec in the same commit (ENG-531).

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
