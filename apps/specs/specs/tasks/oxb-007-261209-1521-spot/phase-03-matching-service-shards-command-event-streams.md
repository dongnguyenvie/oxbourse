---
title: "OXB-7.3 Matching service: shards, command/event streams, snapshot and replay, backpressure"
id: OXB-7.3
kind: phase
plan: OXB-7
status: in-progress
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-3
blocked_by: [OXB-7.2, OXB-2.9]
specs: [EXC-23, EXC-24, EXC-28, SPT-20]
created: 2026-12-09
updated: "2026-12-09"
order: 3
started: "2026-12-09"
started_at: "2026-12-09T10:40:49.658Z"
---

# OXB-7.3 Matching service: shards, command/event streams, snapshot and replay, backpressure

Plan: [OXB-7](./plan)

## Goal

Restart from snapshot + replay gives the same state.

## Spec

EXC-23, EXC-24, EXC-28, SPT-20; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/engines/matching/src/{shard,codec}.rs`, `apps/rust-api/crates/app/src/matching/{mod,shard,store}.rs`
- Modify: `apps/rust-api/crates/engines/matching/src/lib.rs` (exports), `apps/rust-api/crates/app/{Cargo.toml,src/lib.rs}` (deps `oxb_engine_matching`, `oxb_infra_eventlog`; `pub mod matching`), `Cargo.lock`, `apps/specs/specs/oxbourse/spot.md` (SPT-23..26), `apps/specs/specs/oxbourse/exchange.md` (EXC-23 `ENGINE_SHARDS` format, EXC-28 default)

## Steps

1. No generator covers an engine crate or the service runtime; hand-written.
2. Engine (pure): `Symbol`, `ShardCommand` / `EventBatch` / `Outcome`, `Snapshot` / `BookState` (restore keeps queue order), `Shard` (single-threaded reference), `codec` (deterministic bytes).
3. Service `oxb_app::matching`: `ShardMap` (`ENGINE_SHARDS`), `run_shard` (router + publisher, one thread per book, in-band snapshots, recovery from the newest snapshot with byte comparison of replayed records), `SnapshotStore` (object storage, memory), `engine_busy` (EXC-28).

## Acceptance

- [x] One event record per command, event sequence = command sequence, `expectLast` single writer (SPT-23).
- [x] Snapshot every `SNAPSHOT_EVERY` and at clean shutdown; restart = newest snapshot + replay, replayed records compared byte for byte with the published ones (EXC-24, SPT-25).
- [x] Bounded queues everywhere; reading stops at `ENGINE_MAX_INFLIGHT` unpublished; `engine_busy` for the gateway (EXC-28, SPT-26).

## Gates

- [x] `pnpm gates:rust`

## Notes

- Branch based on `task/oxb-7-2` (book + Matcher not yet on `plan/oxb-7`).
- Not wired into `Service::Matching` yet: no event log driver nor `ENGINE_SHARDS` / `SNAPSHOT_EVERY` / `ENGINE_MAX_INFLIGHT` in `oxb_kernel_config` exists (NATS config is absent). Whoever wires the shared event log for the gateway (OXB-7.5) adds the config group and starts one `run_shard` per shard of `ShardMap` in `oxb_app::service::engine`.
- Replay determinism test (1 M commands, SPT-20) is OXB-7.14; `Shard` is its reference.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
