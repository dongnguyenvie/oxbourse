---
title: "OXB-9.10 Benchmark: mirroring latency for 1000 copiers"
id: OXB-9.10
kind: phase
plan: OXB-9
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-10
blocked_by: [OXB-9.3, OXB-9.13]
specs: [CPY-24]
created: 2026-12-09
updated: "2026-12-10"
order: 10
started: "2026-12-09"
minutes: 0
rerun: yes
finished: "2026-12-10"
---

# OXB-9.10 Benchmark: mirroring latency for 1000 copiers

Plan: [OXB-9](./plan)

## Goal

Meets CPY-24 or records the gap.

## Spec

CPY-24; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/modules/copytrading/benches/mirror_latency.rs`
- Modify: `apps/rust-api/crates/modules/copytrading/Cargo.toml` (`[[bench]]`, dev-dependency `oxb_kernel_http`)

## Steps

1. Bench binary (`harness = false`) that seeds 1 000 copy wallets on one portfolio, publishes lead fills through a mock `MirrorVenue`, and times `MirrorEngine::fan_out` plus one `work()` task per wallet (what `wake` spawns) on a real Postgres.

## Acceptance

- [x] `BENCH_DATABASE_URL=postgres://… cargo bench -p oxb_mod_copytrading` prints p50/p99 and exits non-zero above 200 ms.
- [ ] p99 ≤ 200 ms (CPY-24): **not met**, gap recorded in Notes.

## Gates

- [x] `pnpm gates:rust`

## Notes

**Result: CPY-24 not met on this hardware (gap recorded).** 1 000 copiers, one fill each, 20 measured fills after 2 warm-up, Postgres 17 in Docker on a 10-core Apple M4 (the host was shared and loaded, load average 12–25, so numbers are noisy; the best quiet runs are below, loaded runs were 2–10× worse).

| Pool | fan-out commit p50 / p99 | fill → copier order p50 / p99 | fill → all 1000 done |
|---|---|---|---|
| 20 (default `DbOptions`) | 11 / 25 ms | 390 / 508 ms | 470 ms p50, 538 ms max |
| 50 | 11 / 24 ms | 324 / 414 ms | 389 ms p50, 430 ms max |

Setting the simulated futures `place` round trip to 0, 1 or 5 ms changed nothing (it holds no connection), so the engine round trip is not the bottleneck; the 50 ms fan-out poll adds up to 50 ms on top of the figures.

**Bottleneck: the database, not the fan-out.** The fan-out transaction for 1 000 wallets is ~11 ms. The rest is 1 000 copier tasks queueing on the pool: each `work()` runs one transaction (lock wallet row, read oldest pending copy, margin transfer) and a second autocommit write (`finish`), i.e. 2 commits and ~6 round trips per copier, about 2 500 copies/s. A larger pool helps little (50 vs 20: −20 %) because Postgres commits become the limit.

**Not covered by the bench:** `fund`/`place` are simulated (one insert on the copier's transaction, a sleep), so the real ledger transfer and futures order path will add to these figures. Likely fixes for a follow-up (engine code untouched here): merge the `finish` write into one transaction with the margin transfer when the order is placed through an in-process futures path, or batch the pending copies of a fill per shard of wallets (one transaction per ~50 wallets) so commits drop from 2 000 to ~40.

Run: `BENCH_DATABASE_URL=postgres://postgres:pw@localhost:5432/bench cargo bench -p oxb_mod_copytrading --bench mirror_latency` (knobs `BENCH_COPIERS`, `BENCH_FILLS`, `BENCH_PLACE_MS`, `BENCH_POOL`). The bench migrates the database it points at and creates a `bench_ledger` table there: use a scratch database.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 0m: Bench binary (benches/mirror_latency.rs) with mock venue on real Postgres; CPY-24 NOT met: p99 ~410-510 ms for 1000 copiers (pool 50/20), bottleneck is DB commits across 1000 copier txs; gap and fixes in Notes.
- 2026-12-09 done → blocked (Dong Nguyen): waiting for OXB-9.13
- 2026-12-10 blocked → done (Dong Nguyen): Work landed since (plans 2-14 on master); closed by OXB-15 triage.
