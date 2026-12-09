---
title: "OXB-2.10 Cluster runtime: Redis pub/sub realtime, transactional outbox relay, DEPLOY_MODE cluster"
id: OXB-2.10
kind: phase
plan: OXB-2
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-2-10
blocked_by: [OXB-2.9]
specs: [EXC-25, EXC-26]
created: 2026-12-09
updated: "2026-12-09"
order: 10
started: "2026-12-09"
finished: "2026-12-09"
minutes: 9
---

# OXB-2.10 Cluster runtime: Redis pub/sub realtime, transactional outbox relay, DEPLOY_MODE cluster

Plan: [OXB-2](./plan)

## Goal

API replicas share realtime fan-out, rate limits and sessions; an outbox table and relay deliver at least once with idempotent consumers.

## Spec

EXC-25, EXC-26; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/infra/events/src/to_log.rs`
- Modify: `apps/rust-api/crates/infra/events/src/lib.rs`, `apps/rust-api/crates/infra/events/Cargo.toml`, `apps/rust-api/Cargo.lock`, `apps/specs/specs/oxbourse/exchange.md` (EXC-26 text)

## Steps

1. Audit what exists: Redis pub/sub driver (`oxb_infra_pubsub`, realtime hub fan-out through it), Redis rate limits (`oxb_infra_ratelimit` on the cache), `DEPLOY_MODE` refusals (`oxb_kernel_config`, `oxb_app::deploy`), Postgres outbox + relay (`oxb_infra_events`).
2. Add `forward_to_log`: an outbox listener that appends the payload to the `EventLog` under the event id (idempotent, EXC-26).
3. Write the implementation into EXC-26.

## Acceptance

- [x] Cluster mode refuses memory drivers / missing `REDIS_URL` (existing, ENG-488).
- [x] Realtime and rate limits are shared through Redis in cluster mode (existing drivers).
- [x] Outbox events can be relayed to the event log at least once, stored once per event id.

## Gates

- [x] `pnpm gates:rust`

## Notes

Most of the cluster runtime predates this ticket (boilerplate ENG-488/ENG-589). No engine publishes to the log yet: the first engine ticket calls `forward_to_log` in its `jobs()`. Contract tests of the forwarder belong to OXB-2.13.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 9m: forward_to_log outbox listener (EXC-26); Redis pubsub/ratelimit/DEPLOY_MODE cluster already present, documented in EXC-26
