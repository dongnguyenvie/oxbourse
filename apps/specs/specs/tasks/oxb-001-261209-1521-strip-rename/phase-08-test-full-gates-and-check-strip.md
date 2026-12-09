---
title: "OXB-1.8 Test: full gates and check:strip on the plan branch"
id: OXB-1.8
kind: phase
plan: OXB-1
status: todo
area: test
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-1.1, OXB-1.2, OXB-1.3, OXB-1.4, OXB-1.5, OXB-1.6, OXB-1.7]
specs: [ENG-561]
created: 2026-12-09
updated: 2026-12-09
order: 8
---

# OXB-1.8 Test: full gates and check:strip on the plan branch

Plan: [OXB-1](./plan)

## Goal

Every gate (§3.11) is green and `pnpm check:strip` reports no hit.

## Spec

ENG-561; rules not yet specified are written into the spec in the same commit (ENG-531).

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
