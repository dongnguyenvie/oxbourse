---
title: "OXB-7.5 Order gateway: validation filters, holds, native order operations"
id: OXB-7.5
kind: phase
plan: OXB-7
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-7.3, OXB-3.3]
specs: [SPT-3, SPT-8, XAP-2, XAP-5]
created: 2026-12-09
updated: 2026-12-09
order: 5
---

# OXB-7.5 Order gateway: validation filters, holds, native order operations

Plan: [OXB-7](./plan)

## Goal

Members place and cancel orders through the native API.

## Spec

SPT-3, SPT-8, XAP-2, XAP-5; rules not yet specified are written into the spec in the same commit (ENG-531).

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
