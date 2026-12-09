---
title: "OXB-2.9 Crate oxb_infra_eventlog: EventLog trait, in-process driver, NATS JetStream driver"
id: OXB-2.9
kind: phase
plan: OXB-2
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-2-9
blocked_by: [OXB-1.1]
specs: [EXC-21, EXC-26]
created: 2026-12-09
updated: "2026-12-09"
order: 9
started: "2026-12-09"
finished: "2026-12-09"
minutes: 6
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

- Create: `apps/rust-api/crates/infra/eventlog/` (Cargo.toml, src/lib.rs, memory.rs, jetstream.rs, contract.rs)
- Modify: `apps/rust-api/Cargo.toml` (workspace dep `async-nats`), `apps/rust-api/Cargo.lock`, `apps/specs/specs/oxbourse/exchange.md` (EXC-21 trait detail)

## Steps

1. `pnpm gen rust:component eventlog memory`, renamed to `EventLog`.
2. Trait `EventLog` (append with msg id + expect-last, last_seq, read from seq with live tail), `Subject` `cmd|evt.<engine>.<shard>`.
3. Drivers `memory` (default) and `jetstream` (async-nats, one stream per subject); `contract` suite functions both run.

## Acceptance

- [x] `oxb_infra_eventlog` builds with `memory`, `jetstream` and `contract`; both drivers implement one trait.
- [x] Contract cases: order, read-from + tail, duplicate msg id, expect-last, subject isolation, invalid input.

## Gates

- [x] `pnpm gates:rust`

## Notes

- Not wired into `Deps`/`oxb_app` yet: OXB-2.10/2.11 pick the driver by `DEPLOY_MODE`. Contract suite runs in OXB-2.13 (driver tests are ignored stubs; jetstream only with `NATS_URL`).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 6m: oxb_infra_eventlog: EventLog trait, memory + jetstream drivers, contract suite fns; EXC-21 detailed
