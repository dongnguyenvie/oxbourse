---
title: {{fullTitle}}
id: {{id}}
kind: phase
plan: {{plan}}
status: todo
area: {{area}}
model: {{model}}
brainstorm: {{brainstorm}}
priority: {{priority}}
owner: {{owner}}
branch:
blocked_by: {{blockedBy}}
specs: {{specs}}
created: {{created}}
updated: {{created}}
order: {{order}}
---

# {{id}} {{title}}

Plan: [{{plan}}](./plan)

## Goal

<!-- One or two sentences: the state of the repo when this phase is done. -->

## Spec

<!-- Rule IDs this phase implements or adds. Code cites them. -->

## Brainstorm

<!-- Only when `brainstorm: yes`: before any code, 2–3 options with trade-offs, the one chosen and
     why. Delete this section when `brainstorm: no`. -->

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

- [ ] <!-- fast checks only: {{fastChecks}}; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
