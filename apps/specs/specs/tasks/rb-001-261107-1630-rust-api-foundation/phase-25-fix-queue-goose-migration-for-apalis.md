---
title: "RB-1.25 Fix: queue: goose migration for apalis tables, QUEUE_DRIVER=postgres"
id: RB-1.25
kind: phase
plan: RB-1
status: done
area: rust
model: haiku
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-25
blocked_by: [RB-1.24]
fixes: RB-1.20
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 25
started: "2026-11-07"
finished: "2026-11-07"
minutes: 3
---

# RB-1.25 Fix: queue: goose migration for apalis tables, QUEUE_DRIVER=postgres

Plan: [RB-1](./plan) · found by [RB-1.20](./phase-20-tests)

## Bug

- Failing test: <!-- the failing test: file and name, or the command -->
- Expected: one goose migration in apps/api/migrations (pnpm --filter api db:new queue_apalis_tables sql) with the apalis-sql 0.7.4 schema copied from its migrations; rb_infra_queue does not run apalis migrations at boot; config accepts postgres for QUEUE_DRIVER with its refusals; pnpm --filter api check:migrations passes
- Actual: the apalis-sql tables have no goose migration (Go owns the schema during the port) and rb_kernel_config does not accept QUEUE_DRIVER=postgres: no migration, postgres not accepted

## Files owned

- Create: apps/api/migrations/20261107102247_queue_apalis_tables.sql (apalis-sql 0.7.4 postgres migrations, in order, goose StatementBegin blocks; Down drops schema apalis and generate_ulid)
- Modify: apps/rust-api/crates/kernel/config/src/groups.rs (Driver::Postgres; QUEUE_DRIVER accepts postgres, CACHE_DRIVER and PUBSUB_DRIVER still memory/redis), apps/rust-api/.env.example (comment)

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for RB-1.20.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] fast checks only (`pnpm gates:rust`); RB-1.20 reruns the tests

## Notes

- The Bug section's failing-test line was never filled in (placeholder); reproduced by reading instead: `kernel/config` `driver()` rejected `QUEUE_DRIVER=postgres` ("is not implemented (memory, redis)"), and no goose migration created the apalis tables. No test was run (no DB here, per phase rules).
- Fixed: the apalis-sql 0.7.4 postgres migrations (10 files, in order) copied into `20261107102247_queue_apalis_tables.sql`, each in a goose `StatementBegin` block; Down drops schema `apalis` and `generate_ulid()` and keeps `pgcrypto`. `rb_infra_queue` already never runs apalis migrations (no `migrate` feature, no `setup` call).
- Config: `Driver::Postgres` added; only `QUEUE_DRIVER` accepts it. Its refusals are the existing ones: cluster requires redis for all three drivers (kept, so postgres is refused in cluster); `--worker=false` is refused for memory only.
- Not verified against a live Postgres: the SQL is copied, not executed. RB-1.20 must run `db:migrate` and a postgres queue enqueue/dequeue.
- Tests needed: integration (Postgres) migration applies and Down reverts; config unit `QUEUE_DRIVER=postgres` accepted, `CACHE_DRIVER=postgres` refused, cluster refuses postgres queue.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 3m: Added goose migration 20261107102247_queue_apalis_tables.sql (apalis-sql 0.7.4 postgres schema, 10 migrations in order; Down drops schema apalis). rb_kernel_config: Driver::Postgres accepted by QUEUE_DRIVER only; cluster and workers-off refusals unchanged. gates:rust and check:migrations pass; SQL not run against Postgres (RB-1.20).
