---
title: OXB-4.6 Candles and public trades store and candles operation
id: OXB-4.6
kind: phase
plan: OXB-4
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-4.5]
specs: [MKD-10, MKD-11]
created: 2026-12-09
updated: 2026-12-09
order: 6
---

# OXB-4.6 Candles and public trades store and candles operation

Plan: [OXB-4](./plan)

## Goal

UTC-aligned candles stored and served for index and market symbols.

## Spec

MKD-10, MKD-11; rules not yet specified are written into the spec in the same commit (ENG-531).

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
