---
title: "OXB-3.9 Admin: assets and networks pages"
id: OXB-3.9
kind: phase
plan: OXB-3
status: blocked
area: web
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-9
blocked_by: [OXB-3.2]
specs: [XAD-12, XAD-1]
created: 2026-12-09
updated: "2026-12-09"
order: 9
started: "2026-12-09"
minutes: 0
---

# OXB-3.9 Admin: assets and networks pages

Plan: [OXB-3](./plan)

## Goal

Staff add, edit and enable/disable assets and networks.

## Spec

XAD-12, XAD-1; rules not yet specified are written into the spec in the same commit (ENG-531).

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
- 2026-12-09 in-progress → blocked (Dong Nguyen): No admin API exists: the assets module (OXB-3.2) has only listAssets/getAsset (public, enabled only). No phase owns adminListAssets / adminCreateAsset / adminUpdateAsset / network create+update (with assets.changed publish), so the Orval client has nothing to call and web may not hand-write fetches (ENG-66). Needs a rust phase (or a widened 3.2) adding those admin-assets operations; then this phase builds pages under apps/web (features/admin-assets, views/admin/assets, pages/admin/assets, EN+VI keys).
