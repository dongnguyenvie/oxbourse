---
title: "OXB-1.2 Delete apps/mobile and its scripts, gates and config"
id: OXB-1.2
kind: phase
plan: OXB-1
status: todo
area: infra
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: []
specs: [EXC-4]
created: 2026-12-09
updated: 2026-12-09
order: 2
---

# OXB-1.2 Delete apps/mobile and its scripts, gates and config

Plan: [OXB-1](./plan)

## Goal

`apps/mobile` is gone with every script, gate, generator target and config line that named it (§3.9 An app not built).

## Spec

EXC-4; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- [ ] <!-- fast checks only: `pnpm gates:infra`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
