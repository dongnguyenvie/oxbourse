---
title: "OXB-3.2 Module assets: registry reads, cache with assets.changed event, seed of ETH, USDT, USDC, BTC"
id: OXB-3.2
kind: phase
plan: OXB-3
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-3.1]
specs: [WAL-2, WAL-3, WAL-4, WAL-6]
created: 2026-12-09
updated: 2026-12-09
order: 2
---

# OXB-3.2 Module assets: registry reads, cache with assets.changed event, seed of ETH, USDT, USDC, BTC

Plan: [OXB-3](./plan)

## Goal

Registry operations and seed exist; other modules read assets through assets_port.

## Spec

WAL-2, WAL-3, WAL-4, WAL-6; rules not yet specified are written into the spec in the same commit (ENG-531).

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
