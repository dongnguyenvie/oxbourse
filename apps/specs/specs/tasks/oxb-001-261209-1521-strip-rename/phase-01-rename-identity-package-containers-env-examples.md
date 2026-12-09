---
title: "OXB-1.1 Rename identity: package, containers, env examples, API identity, rb_ crate prefix to oxb_"
id: OXB-1.1
kind: phase
plan: OXB-1
status: done
area: infra
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: dongnguyenvie/oxb-1-1
blocked_by: []
specs: [ENG-595]
created: 2026-12-09
updated: "2026-12-09"
order: 1
started: "2026-12-09"
finished: "2026-12-09"
minutes: 20
---

# OXB-1.1 Rename identity: package, containers, env examples, API identity, rb_ crate prefix to oxb_

Plan: [OXB-1](./plan)

## Goal

Every Boilerplate name outside the spec is Oxbourse (§3.3 table) and Rust crates use the `oxb_` prefix; `pnpm check:strip --group names` is clean.

## Spec

ENG-595; rules not yet specified are written into the spec in the same commit (ENG-531).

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

- `.github/workflows/api-image.yml` still names `rust-ts-boilerplate-api` (repo rule: no workflow edits); `apps/mobile` hits go with OXB-1.2. `/healthz` has no `service` field, so none was changed. The `specs/oxbourse` pattern was dropped from `scripts/strip-terms.mjs` (the spec folder already has that name). Web i18n `Boilerplate` copy is left to OXB-1.6.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 20m: oxb_ crate prefix, package, containers, env examples, realtime subprotocol, OpenAPI title, spec names; gen:check, lint:names, format:check, task check pass
