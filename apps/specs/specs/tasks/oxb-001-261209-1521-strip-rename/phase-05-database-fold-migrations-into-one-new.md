---
title: "OXB-1.5 Database: fold migrations into one new baseline"
id: OXB-1.5
kind: phase
plan: OXB-1
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-1.3, OXB-1.4]
specs: [ENG-400]
created: 2026-12-09
updated: 2026-12-09
order: 5
---

# OXB-1.5 Database: fold migrations into one new baseline

Plan: [OXB-1](./plan)

## Goal

One baseline migration holds the kept tables only; check:migrations and check:user-data pass on an empty database (§3.7).

## Spec

ENG-400; rules not yet specified are written into the spec in the same commit (ENG-531).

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
