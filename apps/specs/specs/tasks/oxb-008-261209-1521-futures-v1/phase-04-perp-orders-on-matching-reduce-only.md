---
title: "OXB-8.4 Perp orders on matching: reduce-only, stop, TP/SL triggers"
id: OXB-8.4
kind: phase
plan: OXB-8
status: todo
area: rust
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-8.3, OXB-7.3]
specs: [FUT-3, FUT-4, FUT-6]
created: 2026-12-09
updated: 2026-12-09
order: 4
---

# OXB-8.4 Perp orders on matching: reduce-only, stop, TP/SL triggers

Plan: [OXB-8](./plan)

## Goal

Triggers fire from mark or last ticks deterministically.

## Spec

FUT-3, FUT-4, FUT-6; rules not yet specified are written into the spec in the same commit (ENG-531).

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
