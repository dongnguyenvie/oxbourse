---
title: "OXB-2.3 Check script: GitHub workflows use workflow_dispatch only"
id: OXB-2.3
kind: phase
plan: OXB-2
status: cancelled
area: infra
model: haiku
brainstorm: no
priority: P0
owner:
branch:
blocked_by: []
specs: [SEC-7]
created: 2026-12-09
updated: "2026-12-09"
order: 3
---

# OXB-2.3 Check script: GitHub workflows use workflow_dispatch only

Plan: [OXB-2](./plan)

## Goal

`pnpm check:workflows` fails on any workflow trigger other than workflow_dispatch and runs in gates:infra.

## Spec

SEC-7; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- 2026-12-09 todo → cancelled: Owner: no workflow tasks for now; CI is a later owner-triggered item (SEC-7).
