---
title: "OXB-2.9 Crate oxb_infra_eventlog: EventLog trait, in-process driver, NATS JetStream driver"
id: OXB-2.9
kind: phase
plan: OXB-2
status: todo
area: rust
model: opus
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-1.1]
specs: [EXC-21, EXC-26]
created: 2026-12-09
updated: 2026-12-09
order: 9
---

# OXB-2.9 Crate oxb_infra_eventlog: EventLog trait, in-process driver, NATS JetStream driver

Plan: [OXB-2](./plan)

## Goal

Engines and services publish and consume commands and events through one trait, with in-process and JetStream drivers passing one contract suite.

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

- [ ] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log
