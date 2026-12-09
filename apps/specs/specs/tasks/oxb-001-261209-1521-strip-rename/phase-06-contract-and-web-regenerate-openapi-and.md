---
title: "OXB-1.6 Contract and web: regenerate openapi and Orval, strip demo features and pages"
id: OXB-1.6
kind: phase
plan: OXB-1
status: todo
area: web
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-1.5, OXB-1.2]
specs: [EXC-4]
created: 2026-12-09
updated: 2026-12-09
order: 6
---

# OXB-1.6 Contract and web: regenerate openapi and Orval, strip demo features and pages

Plan: [OXB-1](./plan)

## Goal

openapi.yaml and the web Orval output have no removed tags; the web app has no demo features, a placeholder home, and its gates pass (§3.8, §3.9).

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

- [ ] <!-- fast checks only: `pnpm gates:web`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
