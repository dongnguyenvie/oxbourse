---
title: OXB-7.12 Market-maker bot service
id: OXB-7.12
kind: phase
plan: OXB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-12
blocked_by: [OXB-7.8]
specs: [PAP-10, PAP-11, XAD-22]
created: 2026-12-09
updated: "2026-12-09"
order: 12
started: "2026-12-09"
finished: "2026-12-09"
minutes: 1
---

# OXB-7.12 Market-maker bot service

Plan: [OXB-7](./plan)

## Goal

The bot quotes around the index with limits and a kill switch.

## Spec

PAP-10, PAP-11, XAD-22; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/app/src/mm_bot/{mod,config,quote}.rs`
- Modify: `crates/app/src/{lib,service}.rs`, `crates/app/Cargo.toml` (+ lock), `.env.example`, `oxbourse/paper.md` (PAP-12)

## Steps

1. Pure ladder (`quote.rs`): bids floor / asks ceil to the tick, skew by inventory, limits.
2. `MmConfig` from `MM_*` (`config.rs`), off by default, production refused.
3. `mm_bot::run` (`mod.rs`): spot `UseCases` as the system member, post-only ladder around the index, replace on move or age, rate limit, kill file, stop on missing, stale or degraded index; wired as `Service::MmBot`.

## Acceptance

- [x] Quotes N levels around the index on `MM_SYMBOLS` (PAP-10)
- [x] Inventory, order-rate, kill-switch and degraded-index limits (PAP-11)

## Gates

- [x] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 1m: mm_bot: ladder around the index via spot use cases, MM_* config, kill file, limits (PAP-12)
