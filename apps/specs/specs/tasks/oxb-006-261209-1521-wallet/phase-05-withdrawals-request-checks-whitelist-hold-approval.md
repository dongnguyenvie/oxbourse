---
title: "OXB-6.5 Withdrawals: request, checks, whitelist, hold, approval states"
id: OXB-6.5
kind: phase
plan: OXB-6
status: todo
area: rust
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-3.3]
specs: [WAL-20, WAL-21, WAL-26, SEC-9]
created: 2026-12-09
updated: 2026-12-09
order: 5
---

# OXB-6.5 Withdrawals: request, checks, whitelist, hold, approval states

Plan: [OXB-6](./plan)

## Goal

Withdrawals move through WAL-21 with holds released on failure.

## Spec

WAL-20, WAL-21, WAL-26, SEC-9; rules not yet specified are written into the spec in the same commit (ENG-531).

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
