---
title: "OXB-9.9 Copy: EN and VI text for copy trading"
id: OXB-9.9
kind: phase
plan: OXB-9
status: done
area: web
model: haiku
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-9
blocked_by: [OXB-9.6, OXB-9.7]
specs: [XUI-9]
created: 2026-12-09
updated: "2026-12-10"
order: 9
started: "2026-12-09"
finished: "2026-12-10"
minutes: 14
---

# OXB-9.9 Copy: EN and VI text for copy trading

Plan: [OXB-9](./plan)

## Goal

Every key in both locales.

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
- 2026-12-10 in-progress → done (Dong Nguyen) in 14m: Audited copy trading EN and VI text (copyDesk, copyLeaderboard, admin.copyTrading, nav, app.copy). Added LEAD_* error text (copyDesk.errors and admin.errors), reworded the fixed_ratio hint in both locales, and aligned VI suspended wording to tạm ngưng. Gates: pnpm gates:web green (check:i18n 1335 keys, parity ok).
