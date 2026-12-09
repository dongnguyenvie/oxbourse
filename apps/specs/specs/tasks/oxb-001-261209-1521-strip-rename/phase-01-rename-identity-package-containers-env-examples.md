---
title: "OXB-1.1 Rename identity: package, containers, env examples, API identity, rb_ crate prefix to oxb_"
id: OXB-1.1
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
specs: [ENG-595]
created: 2026-12-09
updated: 2026-12-09
order: 1
---

# OXB-1.1 Rename identity: package, containers, env examples, API identity, rb_ crate prefix to oxb_

Plan: [OXB-1](./plan)

## Goal

Every Boilerplate name outside the spec is Oxbourse (§3.3 table) and Rust crates use the `oxb_` prefix; `pnpm check:strip --group names` is clean.

## Spec

ENG-595; rules not yet specified are written into the spec in the same commit (ENG-531).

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
