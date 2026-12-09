---
title: OXB-7.7 API keys with HMAC signing and rate limits
id: OXB-7.7
kind: phase
plan: OXB-7
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-2.10]
specs: [XAP-3, XAP-4]
created: 2026-12-09
updated: 2026-12-09
order: 7
---

# OXB-7.7 API keys with HMAC signing and rate limits

Plan: [OXB-7](./plan)

## Goal

Members create API keys; signed requests work.

## Spec

XAP-3, XAP-4; rules not yet specified are written into the spec in the same commit (ENG-531).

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
