---
title: "RB-1.9 infra queue: apalis wrapper, jobs, schedules, drivers"
id: RB-1.9
kind: phase
plan: RB-1
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-9
blocked_by: [RB-1.6]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 9
started: "2026-11-07"
finished: "2026-11-07"
minutes: 1
---

# RB-1.9 infra queue: apalis wrapper, jobs, schedules, drivers

Plan: [RB-1](./plan)

## Goal

`rb_infra_queue` wraps apalis 0.7 behind our `Queue` trait and `JobRegistry`: jobs named `<module>.<job-kebab>` with JSON payloads, enqueue with options (delay, dedupe id, max attempts), handlers that return ok / retry / `Permanent` (no retry), cron schedules in UTC that fire once per tick across processes, worker concurrency and graceful shutdown from config; drivers postgres (apalis-sql), redis (apalis-redis) and memory (tests), chosen by `QUEUE_DRIVER`.

## Spec

Go `component/queue` (+ `memory`, `redis`), *Jobs and events* and *Redis drivers and deploy modes* of `docs/api-architecture.md`; ENG-102, ENG-103, ENG-483..486, ENG-488; RB-1.2 rules.

## Files owned

- Create/modify: `apps/rust-api/crates/infra/queue/**`.

## Steps

1. Read the apalis 0.7 docs for: storage per backend, job ids / idempotency, retries and backoff, cron (`apalis-cron`), shutdown. Where apalis lacks a Go semantic (dedupe id, once-per-tick across processes), implement it in the wrapper (e.g. a unique key in Postgres / `SET NX` in Redis) and say how in Notes.
2. Modules see only our types: no apalis type in the public API.
3. The apalis Postgres tables: note how they are created (apalis migrations at boot vs our schema) and pick the one that keeps goose as schema owner during the port; write it in Notes for the spec.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-9` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] A rustdoc example registers a job and a schedule and enqueues with a dedupe id.

## Gates

- [ ] `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.9 blocked`, never done.

## Notes

- **Shape** (ENG-587, ENG-588): `Queue` trait (object safe, boxed futures: `enqueue`, `cancel`) + `QueueExt::enqueue_json`; `JobRegistry` (`register`, `register_with`, `register_typed`, `declare`, `schedule`, `merge`, `check`); `QueueService` (`memory()`, `connect(QueueDriver)`, `start(registry, WorkerConfig) -> Workers`, `Workers::shutdown()`). No apalis type is public. Rustdoc example in `lib.rs` (register, schedule, dedupe enqueue, cancel).
- **Wrapper owns the semantics, apalis delivers and stores**: every driver runs one `Dispatcher`. A retryable failure re-enqueues the envelope (same id, attempt + 1) at the Go backoff (doubling, 1 h cap) and acks the apalis task; `Permanent` / last attempt logs ERROR (dead) and acks. Timeout per attempt and panics (handler runs in a spawned task) are retryable. Unknown name: 25 attempts (Go `unknownMaxRetry`). apalis never retries (Postgres rows inserted with `max_attempts = 1`).
- **Dedupe id** (apalis 0.7 task ids are ULIDs it generates, no custom id): the id travels in our envelope. Postgres: tx-scoped `pg_advisory_xact_lock(hashtextextended('rb.queue:'||id,0))`, then `EXISTS` on `apalis.jobs` (`job->>'id'`, status `Pending`/`Running`), insert only if none. Redis: `SET NX <prefix>queue:job:<id>` (TTL delay + 1 day), deleted when the job is done/dead/cancelled. Memory: an id-state map.
- **Once per tick across processes**: our own tick loop per schedule (spec parsed with `apalis_cron::Schedule`, 5-field gets `0 ` seconds prepended, UTC). Redis: `SET NX <prefix>queue:schedule:<id>:<tick>` (1 day TTL, the Go key). Postgres: insert of id `schedule:<id>:<tick>` deduped against every row under the advisory lock.
- **Cancel**: Postgres deletes `Pending` rows of the id; memory drops a waiting id; Redis sets `<prefix>queue:cancel:<id>` (7 d) checked on delivery (apalis-redis has no delete by id), which also skips a retry of a job running when cancelled.
- **Apalis Postgres tables (for the spec, ENG-593)**: apalis-sql creates `apalis.jobs`, `apalis.workers` and its functions only through its own sqlx migrations (`PostgresStorage::setup`, feature `migrate`). Pick: goose stays schema owner; the `migrate` feature is off (workspace pin has no default features) and the Rust API never calls `setup`. **Follow-up (outside my files)**: a goose migration in `apps/api/migrations` that reproduces the 10 apalis-sql 0.7.4 postgres migrations (`apalis-sql-0.7.4/migrations/postgres/*`) before QUEUE_DRIVER=postgres is used; the plan that moves the schema to sqlx folds it into the baseline.
- **Config follow-up (rb_kernel_config, not owned)**: `Driver` has only memory/redis; add `postgres` for `QUEUE_DRIVER` and map it in `rb_app` to `QueueDriver::Postgres(PostgresOptions::new(DB_URL))`. No JOBS concurrency var exists: `WorkerConfig::default()` = 4 (Go), shutdown budget from `SHUTDOWN_TIMEOUT_MS`.
- **Dependencies**: no new pin; uses the existing `apalis`, `apalis-sql`, `apalis-redis`, `apalis-cron`, `redis` pins. Crate enables apalis feature `limit` (worker concurrency). Features: `postgres`, `redis` on by default so `cargo check --workspace` covers every driver; memory always built. Note: apalis 0.7 pulls its own sqlx 0.8 and redis 0.32 (workspace has sqlx 0.9 / redis 1.8), so the queue opens its own small Postgres pool (`PostgresOptions.max_connections`, default 5) and Redis connection; cargo warns apalis-redis 0.7.4 has future-incompat code (warning only).
- **Edits outside Files owned**: `apps/rust-api/Cargo.lock` (new resolved deps). 
- **Tests needed**: unit `crates/infra/queue/src/job.rs` retry_delay doubles/caps, name validation; unit `registry.rs` duplicate/invalid names, cron parse, `check` missing handler; unit `backend.rs` dispatch outcomes (retry re-enqueue, permanent/dead release, timeout/panic retry); integration (memory) `lib.rs` dedupe while active, replace finished, cancel waiting only, shutdown budget; integration (testcontainers postgres + redis) the same contract suite on every driver (ENG-442) plus tick fires once with two processes.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 1m: rb_infra_queue: Queue trait + JobRegistry over apalis 0.7, drivers memory/postgres/redis, wrapper-owned retries, dedupe, once-per-tick schedules, graceful shutdown; follow-ups: goose migration for apalis tables, QUEUE_DRIVER=postgres in config
