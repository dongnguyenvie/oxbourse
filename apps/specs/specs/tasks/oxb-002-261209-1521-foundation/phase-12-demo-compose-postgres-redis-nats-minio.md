---
title: "OXB-2.12 Demo compose: Postgres, Redis, NATS, MinIO, Mailpit, Prometheus, Grafana"
id: OXB-2.12
kind: phase
plan: OXB-2
status: todo
area: infra
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-2.11]
specs: [OSS-10, OBS-4]
created: 2026-12-09
updated: 2026-12-09
order: 12
---

# OXB-2.12 Demo compose: Postgres, Redis, NATS, MinIO, Mailpit, Prometheus, Grafana

Plan: [OXB-2](./plan)

## Goal

`docker compose up` starts the stack and the provisioned dashboards.

## Spec

OSS-10, OBS-4; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- [ ] <!-- fast checks only: `pnpm gates:infra`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
