---
title: OXB-2.11 Service binaries skeleton and single-mode supervisor
id: OXB-2.11
kind: phase
plan: OXB-2
status: todo
area: rust
model: opus
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-2.7, OXB-2.9]
specs: [EXC-20]
created: 2026-12-09
updated: 2026-12-09
order: 11
---

# OXB-2.11 Service binaries skeleton and single-mode supervisor

Plan: [OXB-2](./plan)

## Goal

`crates/bins` has one binary per service (EXC-20) and `single` runs them as tasks in one process with graceful shutdown.

## Spec

EXC-20; rules not yet specified are written into the spec in the same commit (ENG-531).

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
