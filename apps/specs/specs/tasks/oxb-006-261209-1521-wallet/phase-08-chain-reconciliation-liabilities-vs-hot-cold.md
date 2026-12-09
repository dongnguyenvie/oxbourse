---
title: "OXB-6.8 Chain reconciliation: liabilities vs hot, cold and unswept balances"
id: OXB-6.8
kind: phase
plan: OXB-6
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-6.4, OXB-3.6]
specs: [WAL-27]
created: 2026-12-09
updated: 2026-12-09
order: 8
---

# OXB-6.8 Chain reconciliation: liabilities vs hot, cold and unswept balances

Plan: [OXB-6](./plan)

## Goal

Mismatch above tolerance alerts staff.

## Spec

WAL-27; rules not yet specified are written into the spec in the same commit (ENG-531).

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
