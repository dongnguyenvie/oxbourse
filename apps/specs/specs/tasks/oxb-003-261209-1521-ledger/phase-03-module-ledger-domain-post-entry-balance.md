---
title: "OXB-3.3 Module ledger domain: post entry, balance cache, holds, insufficient funds"
id: OXB-3.3
kind: phase
plan: OXB-3
status: todo
area: rust
model: opus
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-3.1]
specs: [LED-3, LED-5, LED-6, LED-10, LED-11, LED-21]
created: 2026-12-09
updated: 2026-12-09
order: 3
---

# OXB-3.3 Module ledger domain: post entry, balance cache, holds, insufficient funds

Plan: [OXB-3](./plan)

## Goal

`ledger_port::post` writes balanced entries with row locks in account order and enforces LED-6.

## Spec

LED-3, LED-5, LED-6, LED-10, LED-11, LED-21; rules not yet specified are written into the spec in the same commit (ENG-531).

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
