---
title: OXB-2.5 ADRs 0001-0006 and docs/adr index
id: OXB-2.5
kind: phase
plan: OXB-2
status: done
area: docs
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-2-5
blocked_by: []
specs: [OSS-5, EXC-90, EXC-91, EXC-92, EXC-93, EXC-94]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
finished: "2026-12-09"
minutes: 0
---

# OXB-2.5 ADRs 0001-0006 and docs/adr index

Plan: [OXB-2](./plan)

## Goal

docs/adr holds the ADR template and ADRs for the decisions EXC-90..94, linked from the spec.

## Spec

OSS-5, EXC-90, EXC-91, EXC-92, EXC-93, EXC-94; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `docs/adr/README.md`, `docs/adr/template.md`, `docs/adr/0001..0006-*.md`
- Modify: `apps/specs/specs/oxbourse/exchange.md` (EXC-90..94 link their ADR file)

## Steps

1. <!-- generator commands first where one covers it, then hand edits -->

## Acceptance

- [ ] <!-- checkable result -->

## Gates

- [ ] <!-- fast checks only: `pnpm gates:docs`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 0m: ADR template, index and ADRs 0001-0006 in docs/adr; EXC-90..94 link them
