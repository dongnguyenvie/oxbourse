---
title: "OXB-3.1 Migrations: assets, asset_networks, ledger accounts, entries, postings (partitioned), balances, conservation trigger"
id: OXB-3.1
kind: phase
plan: OXB-3
status: todo
area: rust
model: opus
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-2.8]
specs: [LED-1, LED-2, LED-3, LED-4, LED-40, LED-41, WAL-2]
created: 2026-12-09
updated: 2026-12-09
order: 1
---

# OXB-3.1 Migrations: assets, asset_networks, ledger accounts, entries, postings (partitioned), balances, conservation trigger

Plan: [OXB-3](./plan)

## Goal

Schema with the conservation constraint trigger and no UPDATE/DELETE grants on postings.

## Spec

LED-1, LED-2, LED-3, LED-4, LED-40, LED-41, WAL-2; rules not yet specified are written into the spec in the same commit (ENG-531).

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
