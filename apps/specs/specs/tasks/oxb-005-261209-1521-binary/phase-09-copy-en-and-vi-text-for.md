---
title: "OXB-5.9 Copy: EN and VI text for binary and wallet screens"
id: OXB-5.9
kind: phase
plan: OXB-5
status: done
area: web
model: haiku
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-9
blocked_by: [OXB-5.7]
specs: [XUI-9]
created: 2026-12-09
updated: "2026-12-09"
order: 9
started: "2026-12-09"
finished: "2026-12-09"
minutes: 3
---

# OXB-5.9 Copy: EN and VI text for binary and wallet screens

Plan: [OXB-5](./plan)

## Goal

Every key exists in both locales.

## Spec

XUI-9; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 3m: Audit: every binary and wallet key (static and dynamic) already exists in EN and VI from OXB-5.7; check:i18n 896 keys in parity; gates:web pass. No locale edits needed.
