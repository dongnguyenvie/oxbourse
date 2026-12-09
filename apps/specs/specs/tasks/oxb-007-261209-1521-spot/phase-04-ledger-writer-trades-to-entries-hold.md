---
title: "OXB-7.4 Ledger-writer: trades to entries, hold release"
id: OXB-7.4
kind: phase
plan: OXB-7
status: todo
area: rust
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-7.2, OXB-3.4]
specs: [SPT-7, LED-20]
created: 2026-12-09
updated: 2026-12-09
order: 4
---

# OXB-7.4 Ledger-writer: trades to entries, hold release

Plan: [OXB-7](./plan)

## Goal

Every Trade posts one balanced entry.

## Spec

SPT-7, LED-20; rules not yet specified are written into the spec in the same commit (ENG-531).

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
