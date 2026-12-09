---
title: OXB-3.7 Partition maintenance job
id: OXB-3.7
kind: phase
plan: OXB-3
status: done
area: rust
model: sonnet
brainstorm: no
priority: P0
owner:
branch:
blocked_by: [OXB-3.1]
specs: [LED-40]
created: 2026-12-09
updated: "2026-12-09"
order: 7
finished: "2026-12-09"
---

# OXB-3.7 Partition maintenance job

Plan: [OXB-3](./plan)

## Goal

A schedule keeps three months of partitions ahead.

## Spec

LED-40; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/modules/ledger/**` (module skeleton by `pnpm gen rust:module ledger`, job by `rust:job`; `infra/partitions.rs`), `apps/rust-api/crates/app/src/modules/ledger.rs`.
- Modify: `apps/rust-api/crates/app/src/modules/mod.rs`, `apps/rust-api/crates/app/Cargo.toml`, `apps/rust-api/Cargo.lock`, `apps/specs/specs/oxbourse/ledger.md` (LED-40).

## Steps

1. `pnpm gen rust:module ledger`, `pnpm gen rust:job ledger partition-maintenance --cron "17 3 * * *"`.
2. `infra/partitions.rs`: call `ledger_ensure_partitions(3)`, add a per-partition `BEFORE TRUNCATE` guard, return counts.
3. `run_partition_maintenance`: log `ledger_partition_maintenance_ok` / `_failed`, retry on failure.
4. LED-40 in `ledger.md` describes the job.

## Acceptance

- [x] A daily schedule keeps 3 months of partitions ahead (LED-40).
- [x] Every partition has its own TRUNCATE guard (LED-4).
- [x] Run and failure are logged with counts.

## Gates

- [x] `pnpm gates:rust`: format, names, structure, Prettier pass; workspace clippy/check fail only in the dependency `apalis-redis` (redis 0.32.7 vs rustc 1.100 never-type fallback), not in this code; `cargo clippy -p oxb_mod_ledger` is clean.

## Notes

- `oxb_mod_ledger` is created here; OXB-3.3 will add to it and may conflict in lib.rs/Cargo.toml (keep both).
- The job logs structured fields; no metrics crate exists (OXB-3.6 owns ledger metrics).
- OXB-3.11: test that TRUNCATE of a partition raises LEDGER_APPEND_ONLY after the job ran; the migration's first partitions are guarded only after the first run.
- Workspace build breaks on apalis-redis with rustc 1.100 (outside this ticket).

## Log

- 2026-12-09 todo → blocked: Ticket is an unfilled stub (empty Files owned, Steps, Acceptance, Gates) and blocked_by OXB-3.1 has not landed on plan/oxb-3 (no ledger migrations/module). Needs the coordinator to fill the ticket and merge OXB-3.1.
- 2026-12-09 blocked → done: ledger.partition-maintenance daily job keeps 3 months ahead, per-partition TRUNCATE guard, logs
