---
title: "OXB-1.7 Spec and docs: withdraw removed rules, rewrite principles and module map, strip-terms"
id: OXB-1.7
kind: phase
plan: OXB-1
status: todo
area: spec
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-1.3]
specs: [ENG-561, ENG-536]
created: 2026-12-09
updated: 2026-12-09
order: 7
---

# OXB-1.7 Spec and docs: withdraw removed rules, rewrite principles and module map, strip-terms

Plan: [OXB-1](./plan)

## Goal

The spec withdraws the rules of removed modules and mobile, `_index.md` principles describe the exchange, docs name only existing commands; lint:spec and check:docs pass.

## Spec

ENG-561, ENG-536; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- [ ] <!-- fast checks only: `pnpm gates:spec`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
