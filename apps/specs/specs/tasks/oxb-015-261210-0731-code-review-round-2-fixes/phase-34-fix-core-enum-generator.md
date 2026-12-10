---
title: "OXB-15.34 Generators: fix the core:enum generator"
id: OXB-15.34
kind: phase
plan: OXB-15
status: todo
area: core
model: sonnet
brainstorm: no
priority: P2
owner:
branch:
blocked_by: []
specs: [ENG-510, ENG-104]
created: 2026-12-10
updated: 2026-12-10
order: 34
---

# OXB-15.34 Generators: fix the core:enum generator

Plan: [OXB-15](./plan)

## Goal

`pnpm gen core:enum` produces an enum in `packages/core` that passes the gates without hand edits, as found while adding the copy-trading enums in OXB-15.19.

## Spec

<!-- Rule IDs this phase implements or adds. Code cites them. -->

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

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

- [ ] <!-- fast checks only: `pnpm gates:core`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
