---
title: "OXB-2.13 Test: phase 0 contract suites and gates"
id: OXB-2.13
kind: phase
plan: OXB-2
status: todo
area: test
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-2.1, OXB-2.2, OXB-2.3, OXB-2.4, OXB-2.7, OXB-2.8, OXB-2.9, OXB-2.10, OXB-2.11, OXB-2.12]
specs: [EXC-21, EXC-26]
created: 2026-12-09
updated: 2026-12-09
order: 13
---

# OXB-2.13 Test: phase 0 contract suites and gates

Plan: [OXB-2](./plan)

## Goal

Event log contract suite, outbox at-least-once test and money round-trip tests pass.

## Spec

EXC-21, EXC-26; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- [ ] <!-- fast checks only: the gate command of the area (pnpm gates:<area>); pnpm format:check (markdown is formatted by hand); no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
