---
title: "OXB-2.7 Crate oxb_infra_observability: JSON tracing, OTLP export, Prometheus /metrics"
id: OXB-2.7
kind: phase
plan: OXB-2
status: in-progress
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-2-7
blocked_by: [OXB-1.1]
specs: [OBS-1, OBS-2, OBS-3, OBS-5]
created: 2026-12-09
updated: "2026-12-09"
order: 7
started: "2026-12-09"
started_at: "2026-12-09T09:04:17.001Z"
---

# OXB-2.7 Crate oxb_infra_observability: JSON tracing, OTLP export, Prometheus /metrics

Plan: [OXB-2](./plan)

## Goal

Every binary initialises tracing, OTEL and metrics from one crate; /metrics answers on each service.

## Spec

OBS-1, OBS-2, OBS-3, OBS-5; rules not yet specified are written into the spec in the same commit (ENG-531).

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
