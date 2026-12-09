---
title: "RB-1.34 Tests E: cluster boot with Redis (api --worker=false beside worker)"
id: RB-1.34
kind: phase
plan: RB-1
status: done
area: test
model: haiku
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-34
blocked_by: [RB-1.20]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 34
started: "2026-11-07"
finished: "2026-11-07"
minutes: 1
---

# RB-1.34 Tests E: cluster boot with Redis (api --worker=false beside worker)

Plan: [RB-1](./plan)

## Goal

Plan success criterion 3 holds and is shown: `DEPLOY_MODE=cluster` boots `rb_bin_api --worker=false` beside `rb_bin_worker` on Redis drivers, both healthy, a job enqueued by the api runs in the worker, and both stop cleanly on SIGTERM.

## Spec

RB-1.2 rules (deploy modes, ENG-488, ENG-569, ENG-575). Read `apps/rust-api/.env.example` and `docs/rust-api-architecture.md` (deploy modes) only.

## Files owned

- Modify: only a test script or test under `apps/rust-api/` (e.g. `apps/rust-api/scripts/cluster-smoke.sh`) and the plan's *Success criteria* checkbox. A bug in implementation code becomes `pnpm task fix RB-1.34 "<wrong behaviour>" --area rust`.

## Steps

1. Redis without Docker (Docker on this machine is read-only; do not restart it): `brew install redis` if `redis-server` is missing (user-level), then `redis-server --port 56379 --daemonize no` in the background; stop it at the end. Local Postgres on your own port with the Go goose migrations applied (`pnpm --filter api db:migrate`), as the earlier test phases did.
2. `export CARGO_INCREMENTAL=0 CARGO_TARGET_DIR=$HOME/.cache/rust-ts-target`. Env: `DEPLOY_MODE=cluster CACHE_DRIVER=redis PUBSUB_DRIVER=redis QUEUE_DRIVER=redis REDIS_URL=redis://127.0.0.1:56379` plus the database URL and the other required variables (see `.env.example`).
3. Start `rb_bin_api --worker=false` (api port of your own) and `rb_bin_worker`; check `/healthz` and `/readyz` on the api; check that the boot refusals hold (cluster with a memory driver refuses, `--worker=false` with `QUEUE_DRIVER=memory` refuses).
4. Enqueue one job through the queue crate from a small test or example binary and see the worker log run it; send SIGTERM to both and check they exit within the shutdown budget.
5. Tick criterion 3 of the plan *Success criteria* in `plan.md` if all holds; otherwise list what failed in Notes. Commit on `task/rb-1-34` (`test: <what>`, last line `RB-1.34`), merge `origin/plan/rb-1` (never rebase), no AI attribution.

## Acceptance

- [x] Steps 3 and 4 hold and criterion 3 is ticked, or the failure is filed as a fix phase.

## Gates

- [x] `pnpm gates:rust` if you touched Rust files; `pnpm format:check`. Work left: `pnpm task status RB-1.34 blocked`, never done.

## Notes

- Added `apps/rust-api/scripts/cluster-smoke.sh` (refusals, healthz/readyz, enqueue, worker run, SIGTERM stop) and the example `crates/app/examples/cluster_enqueue.rs` (enqueues `housekeeping.events-outbox-sweep`, the sweep every worker registers).
- Environment: no Docker. Own Postgres 18 on port 55432 (goose migrations applied) and Redis on 56379 (brew), both stopped after the run. The Postgres socket dir is `/tmp/rb134pg` (a scratchpad path exceeds the unix socket limit).
- Result: both refusals hold (`CACHE_DRIVER must be redis with DEPLOY_MODE=cluster`; `QUEUE_DRIVER is memory with workers off`). `--worker=false` api and worker both healthy, the api-enqueued job ran in the worker, SIGTERM stopped both with exit 0 and `stopped` in the logs, and the api never ran the job. `rb_bin_cli openapi` prints without `DATABASE_URL`, so plan criterion 3 is ticked.
- Gates: `pnpm gates:rust` and `pnpm format:check` pass.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 1m: Cluster smoke (scripts/cluster-smoke.sh) on redis drivers: both refusals hold, api --worker=false and worker healthy, api-enqueued job ran in the worker, SIGTERM exit 0 on both; plan criterion 3 ticked
