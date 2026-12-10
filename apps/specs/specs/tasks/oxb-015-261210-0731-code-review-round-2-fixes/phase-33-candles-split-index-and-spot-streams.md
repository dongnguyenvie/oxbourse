---
title: "OXB-15.33 Candles: separate index and spot-trade candle streams on the server; web drops the volume filter"
id: OXB-15.33
kind: phase
plan: OXB-15
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P2
owner:
branch:
blocked_by: []
specs: [MKD-25, XUI-23]
created: 2026-12-10
updated: 2026-12-10
order: 33
---

# OXB-15.33 Candles: separate index and spot-trade candle streams on the server; web drops the volume filter

Plan: [OXB-15](./plan)

## Goal

The server publishes index candles and spot-trade candles as separate streams, so the futures chart subscribes to the stream it needs, and the web client's volume filter that tells them apart (added in OXB-15.18) is removed.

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

- [ ] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
