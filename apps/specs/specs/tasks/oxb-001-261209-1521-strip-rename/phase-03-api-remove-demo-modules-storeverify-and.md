---
title: "OXB-1.3 API: remove demo modules, storeverify and imageproc, rebind ports to no-ops"
id: OXB-1.3
kind: phase
plan: OXB-1
status: todo
area: rust
model: opus
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-1.1]
specs: [EXC-4]
created: 2026-12-09
updated: 2026-12-09
order: 3
---

# OXB-1.3 API: remove demo modules, storeverify and imageproc, rebind ports to no-ops

Plan: [OXB-1](./plan)

## Goal

The Rust workspace builds without chats, photos, safety, moderation, subscriptions and their infra crates; kept modules bind removed ports to no-op adapters (§3.6).

## Spec

EXC-4; rules not yet specified are written into the spec in the same commit (ENG-531).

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
