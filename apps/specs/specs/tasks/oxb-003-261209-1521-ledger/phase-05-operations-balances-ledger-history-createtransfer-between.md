---
title: "OXB-3.5 Operations: balances, ledger history, createTransfer between own wallets"
id: OXB-3.5
kind: phase
plan: OXB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-3-5
blocked_by: [OXB-3.3, OXB-3.4]
specs: [LED-30, XAP-1, XAP-2]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
finished: "2026-12-09"
minutes: 11
---

# OXB-3.5 Operations: balances, ledger history, createTransfer between own wallets

Plan: [OXB-3](./plan)

## Goal

Native REST operations with pages and idempotency headers, in openapi.yaml.

## Spec

LED-30, XAP-1, XAP-2; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 11m: listBalances, listLedgerEntries (keyset pages) and createTransfer (Idempotency-Key, one transfer entry) in module ledger, spec LED-32..34
