---
title: "OXB-5.4 Settlement: win, lose, tie, void, idempotent resume"
id: OXB-5.4
kind: phase
plan: OXB-5
status: todo
area: rust
model: opus
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-5.2, OXB-5.3]
specs: [BIN-12, BIN-13, BIN-14]
created: 2026-12-09
updated: 2026-12-09
order: 4
---

# OXB-5.4 Settlement: win, lose, tie, void, idempotent resume

Plan: [OXB-5](./plan)

## Goal

Rounds settle every order exactly once with keys of LED-20.

## Spec

BIN-12, BIN-13, BIN-14; rules not yet specified are written into the spec in the same commit (ENG-531).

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
