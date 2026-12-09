---
title: "OXB-1.4 API: trim sign-in to email OTP and Google"
id: OXB-1.4
kind: phase
plan: OXB-1
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-1.3]
specs: [EXC-2]
created: 2026-12-09
updated: 2026-12-09
order: 4
---

# OXB-1.4 API: trim sign-in to email OTP and Google

Plan: [OXB-1](./plan)

## Goal

Apple, Facebook and phone OTP are removed from auth, config and env examples.

## Spec

EXC-2; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- [ ] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
