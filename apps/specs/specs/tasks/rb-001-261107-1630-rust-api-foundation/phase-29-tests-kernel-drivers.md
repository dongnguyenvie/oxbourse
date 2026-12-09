---
title: "RB-1.29 Tests A: kernel (core, config, db) and queue, events, cache, pubsub, ratelimit drivers"
id: RB-1.29
kind: phase
plan: RB-1
status: done
area: test
model: sonnet
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-29
blocked_by: [RB-1.19, RB-1.26, RB-1.28]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 29
started: "2026-11-07"
finished: "2026-11-07"
minutes: 18
---

# RB-1.29 Tests A: kernel (core, config, db) and queue, events, cache, pubsub, ratelimit drivers

Plan: [RB-1](./plan)

## Goal

Real tests for `rb_kernel_core`, `rb_kernel_config`, `rb_kernel_db`, and the cache, pubsub, ratelimit, queue and events drivers: unit tests for the kernel; the shared driver suites on memory and, with Docker, Postgres and Redis (queue enqueue/dequeue on the app pool with the apalis goose migration applied to an empty database, dedupe, retry, permanent failure, schedules once per tick; events publish/relay/listen with SKIP LOCKED and the retention sweep); transaction, savepoint and after_commit behaviour on Postgres.

## Spec

RB-1.2 rules (ENG-580..599); ENG-441, ENG-442, ENG-565. Read the plan *Overview*, *Design* and *Decisions* only, then the crates you test.

## Files owned

- Modify: tests in `apps/rust-api/crates/kernel/{core,config,db}/**`, `crates/infra/{cache,pubsub,ratelimit,queue,events}/**`, `apps/rust-api/scripts/` (a `test-stack.sh` for Postgres and Redis if needed), `apps/rust-api/package.json` `test`.

## Steps

1. Start Postgres (and Redis) containers, `pnpm --filter api db:migrate` on the empty database (this also proves the apalis migration of RB-1.25).
2. Fill every stub of the listed crates; driver suites run on all drivers the environment has (`REDIS_URL` set for redis).
3. `cargo test --workspace` for these crates with `DATABASE_URL`/`REDIS_URL` exported.

Test phase rules: this phase writes and runs real tests (the owner's rule: tests come last, in test tickets). Fill the `#[ignore = "test ticket: ..."]` stubs in your crates (remove the attribute when the test passes; keep it with the reason if a scenario truly cannot run here). Docker is allowed here on 01 mini-m4 or 04 lap-m2 only: name your containers `rb1-<phase>-*` and use ports 55400+ (A: 554xx, B: 555xx, C: 556xx) so parallel phases never collide; stop and remove them at the end. Postgres schema comes from the Go goose migrations (`pnpm --filter api db:migrate` with your DATABASE_URL). A bug in implementation code is not fixed silently: `pnpm task fix RB-1.29 "<wrong behaviour>" --area rust` (cheapest model, file and expected result named), the phase ends `blocked` with the list, unless the fix is a one-line obvious change (then fix it and note it). Commit on `task/rb-1-29` (`test: <what>`, last line `RB-1.29`), merge `origin/plan/rb-1` (never rebase) before the final gate. Pin any new library exact in `[workspace.dependencies]`, widely used in production only (testcontainers is allowed; prefer plain `docker run` scripts if simpler). `Cargo.lock` conflicts: take plan's side and let cargo normalise.

## Acceptance

- [ ] Every stub of the listed crates passes or has a stated reason; the apalis migration and a Postgres enqueue/dequeue on the app pool pass.

## Gates

- [ ] `pnpm --filter rust-api test` (scoped to the listed crates), `pnpm gates:rust`, `pnpm format:check`. Work left: `pnpm task status RB-1.29 blocked`, never done.

## Notes


## Log

- 2026-11-07 todo → todo: restarted with corrected run notes
- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 18m: Every stub of core, config, db, cache, pubsub, ratelimit, queue and events filled (no #[ignore] left). Memory driver suites plus Postgres (migrated empty DB incl. apalis, enqueue/dequeue on the app pool, dedupe, retry, permanent failure, schedules once per tick across two processes, outbox relay with SKIP LOCKED, sweep, tx/savepoint/after_commit) and Redis (verified earlier on Docker redis; the final run had no Redis because the Docker VM went read-only when the host disk filled). One-line fix: queue redis driver set_enqueue_scheduled(poll_interval) (apalis-redis promoted delayed jobs and retries only every 30s). Added apps/rust-api/scripts/test-stack.sh.
