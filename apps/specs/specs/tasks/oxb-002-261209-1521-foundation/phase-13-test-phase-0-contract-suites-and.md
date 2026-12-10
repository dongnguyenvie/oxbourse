---
title: "OXB-2.13 Test: phase 0 contract suites and gates"
id: OXB-2.13
kind: phase
plan: OXB-2
status: done
area: test
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-2-13
blocked_by: [OXB-2.1, OXB-2.2, OXB-2.3, OXB-2.4, OXB-2.7, OXB-2.8, OXB-2.9, OXB-2.10, OXB-2.11, OXB-2.12, OXB-2.15, OXB-2.16]
specs: [EXC-21, EXC-26]
created: 2026-12-09
updated: "2026-12-10"
order: 13
started: "2026-12-09"
minutes: 29
rerun: yes
finished: "2026-12-10"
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

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 29m: Eventlog memory contract suite (JetStream suite ignored without NATS_URL), money tests incl. i128::MIN display fix, outbox forward_to_log at-least-once tests, observability metrics/redact tests, TS money helper tests (pnpm --filter @repo/core test)
- 2026-12-10 done → blocked (Dong Nguyen): waiting for OXB-2.15
- 2026-12-10 blocked → done (Dong Nguyen): campaign test-send isolated by OXB-2.15
- 2026-12-10 done → blocked (Dong Nguyen): waiting for OXB-2.16
- 2026-12-10 blocked → done (Dong Nguyen): Work landed since (plans 2-14 on master); closed by OXB-15 triage.
