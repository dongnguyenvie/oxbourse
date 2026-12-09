---
title: OXB-6.3 HD deposit addresses from xpub
id: OXB-6.3
kind: phase
plan: OXB-6
status: todo
area: rust
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-3.2]
specs: [WAL-10]
created: 2026-12-09
updated: 2026-12-09
order: 3
---

# OXB-6.3 HD deposit addresses from xpub

Plan: [OXB-6](./plan)

## Goal

depositAddress allocates indexes once per member.

## Spec

WAL-10; rules not yet specified are written into the spec in the same commit (ENG-531).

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
