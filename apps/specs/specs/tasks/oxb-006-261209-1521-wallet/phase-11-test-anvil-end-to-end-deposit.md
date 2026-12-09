---
title: "OXB-6.11 Test: Anvil end-to-end deposit, withdraw, reorg"
id: OXB-6.11
kind: phase
plan: OXB-6
status: todo
area: test
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-6.1, OXB-6.2, OXB-6.3, OXB-6.4, OXB-6.5, OXB-6.6, OXB-6.7, OXB-6.8, OXB-6.9, OXB-6.10]
specs: [WAL-11, WAL-12, WAL-25]
created: 2026-12-09
updated: 2026-12-09
order: 11
---

# OXB-6.11 Test: Anvil end-to-end deposit, withdraw, reorg

Plan: [OXB-6](./plan)

## Goal

An Anvil-backed suite proves deposits, withdrawals and reorg handling.

## Spec

WAL-11, WAL-12, WAL-25; rules not yet specified are written into the spec in the same commit (ENG-531).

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
