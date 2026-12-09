---
title: "OXB-4.1 Crate oxb_infra_feeds: PriceFeed trait, reconnect, replay driver"
id: OXB-4.1
kind: phase
plan: OXB-4
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-4-1
blocked_by: [OXB-2.9]
specs: [MKD-1]
created: 2026-12-09
updated: "2026-12-09"
order: 1
started: "2026-12-09"
finished: "2026-12-09"
minutes: 5
---

# OXB-4.1 Crate oxb_infra_feeds: PriceFeed trait, reconnect, replay driver

Plan: [OXB-4](./plan)

## Goal

The trait, backoff and file replay driver with recorded fixtures.

## Spec

MKD-1; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/infra/feeds/**` (Cargo.toml, src/lib.rs, src/replay.rs, src/contract.rs, fixtures/btcusdt.jsonl)
- Modify: `apps/rust-api/Cargo.lock`, `apps/specs/specs/oxbourse/market-data.md` (MKD-1)

## Steps

1. `pnpm gen rust:component feeds replay`.
2. `PriceFeed` trait, `Tick`, `Backoff` (exponential, jitter, cap 30 s), `run` supervisor with heartbeat.
3. `ReplayFeed` driver and a recorded fixture.

## Acceptance

- [x] Trait, backoff, heartbeat reconnect and replay driver exist; fixtures recorded.

## Gates

- [x] <!-- fast checks only: `pnpm gates:rust`; no tests. Before done: merge the plan branch and run
     them again. Work left: `pnpm task status <id> blocked`, never done. -->

## Notes

Not wired into `Deps` (no module consumes it yet; OXB-4.5 does). Contract/replay tests are ignored stubs for the test ticket (OXB-4.9).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 5m: oxb_infra_feeds: PriceFeed trait, Tick, Backoff, run supervisor with heartbeat, replay driver and fixture
