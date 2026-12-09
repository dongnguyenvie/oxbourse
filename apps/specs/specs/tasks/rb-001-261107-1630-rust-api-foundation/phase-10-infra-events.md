---
title: "RB-1.10 infra events: outbox publish, relay, listeners"
id: RB-1.10
kind: phase
plan: RB-1
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Nolan
branch: task/rb-1-10
blocked_by: [RB-1.6, RB-1.9, RB-1.24]
specs: []
created: 2026-11-07
updated: "2026-11-07"
order: 10
started: "2026-11-07"
finished: "2026-11-07"
minutes: 4
---

# RB-1.10 infra events: outbox publish, relay, listeners

Plan: [RB-1](./plan)

## Goal

`rb_infra_events`: domain events on a Postgres outbox: `publish(&mut Tx, topic, payload)` inserts into `outbox_events` in the caller's transaction; a relay (worker role) claims batches with `FOR UPDATE SKIP LOCKED`, enqueues one job per registered listener with id `<lane>:on:<eventId>`, marks rows relayed, records attempts/errors; `listen::<T>(registry, lane, topic, handler)`; the retention sweep schedule; a memory driver for tests.

## Spec

Go `component/events` (+ `postgres`, `memory`, `relay.go`), `internal/app/events.go`, *Domain events*; ENG-91, ENG-474, ENG-485; RB-1.2 rules.

## Files owned

- Create/modify: `apps/rust-api/crates/infra/events/**`.

## Steps

1. Same table and columns as the goose migration that creates `outbox_events` in `apps/api/migrations` (read it); no schema change.
2. Wake the relay after a publishing commit (`Tx::after_commit` notify) plus a 1 s poll, like Go.

Always: read the plan's *Design* and *Decisions* first, and cite the RB-1.2 rule IDs once merged (before that, cite `RB-1 Design`). Commit on `task/rb-1-10` as you go (`<area>: <what>`, last line the phase id), merge `origin/plan/rb-1` (never rebase) before the final gate. No database, no Docker, no dev server in this phase. No real tests (owner rule): each test you would write is a named skipped stub where the real test will live (Rust `#[test] #[ignore = "test ticket: <scenario>"] fn <name>() {}` in the crate's `#[cfg(test)] mod tests` or `tests/<file>.rs`; JS `test.todo`) and a line under *Tests needed* in Notes (unit / integration / http, file, scenario). A library you add must be widely used in production, never a pre-release; pin it exact in `apps/rust-api/Cargo.toml` `[workspace.dependencies]` and say why in Notes. Small additive edits outside *Files owned* that the change needs are allowed; list them in Notes. `Cargo.lock` conflicts: the coordinator takes one side and runs `cargo check`.

## Acceptance

- [ ] Publish, relay and listen compile against `rb_infra_queue` and `rb_kernel_db` with a rustdoc example.

## Gates

- [ ] `pnpm gates:rust`. Before done: merge `origin/plan/rb-1` and run them again. Work left: `pnpm task status RB-1.10 blocked`, never done.

## Notes

- Shipped `rb_infra_events`: `Publisher` / `PublisherExt::publish_json(&mut Tx, topic, &payload)`, `Router` + `Routes`, `Outbox` (relay_once, sweep, woken), `listen` / `listen_with::<T>(registry, router, lane, topic, handler)` with a `Delivery` (event id, topic, time, attempt), `Relay` / `RelayHandle::shutdown(budget)`, `register_sweep(registry, outbox, clock)`, `job_name` / `job_id`, constants as Go (batch 100, 1 s, 7 days, 10 000, `housekeeping.events-outbox-sweep` at `40 4 * * *`). Drivers: `PostgresOutbox` (feature `postgres`, default) and `MemoryOutbox` (always; `record` / `published` for tests without a `Tx`).
- Same `outbox_events` table, columns and statements as Go; no schema change. `Event` JSON is the Go one (`id`, `topic`, `payload`, `createdAt`), so both APIs read each other's listener jobs.
- `listen` takes the router explicitly (the outbox, `&*outbox`), since `JobRegistry` cannot be a router without editing `rb_infra_queue`; RB-1.15 passes the outbox to each module's `jobs()` (or wraps both).
- Relay shutdown lets the batch in flight finish within the budget, then aborts it (rollback); Go cancels at once. A closed queue (`QueueError::Closed`) rolls the batch back quietly.
- No new library. Edits outside *Files owned*: `apps/rust-api/Cargo.lock` (new path deps of the crate).
- Rustdoc example (`no_run`) compiles (`cargo test --doc -p rb_infra_events`).

### Tests needed

- unit, `crates/infra/events/src/lib.rs`: `job_name` kebab, `job_id` format, empty topic / bad payload refused, `register_sweep` job + schedule.
- unit, `src/routes.rs`: repeated route kept once; one job per lane with `<lane>:on:<eventId>`; closed queue returned as is, other failures joined.
- unit, `src/listen.rs`: registers `<lane>.on-<topic-kebab>` and routes; duplicate refused; undecodable event/payload is permanent.
- unit, `src/relay.rs`: drains on start, tick and wake; full batch followed at once; shutdown quiet on closed queue.
- unit, `src/drivers/memory.rs`: record/published; relay_once marks once; sweep limit.
- integration (Postgres), `src/drivers/postgres.rs`: publish joins tx (rollback leaves no row); commit wakes relay; relay enqueues and marks; failed enqueue records attempts/last_error; two relays SKIP LOCKED relay once; sweep by age and limit.

## Log

- 2026-11-07 todo → in-progress (Nolan)
- 2026-11-07 in-progress → done (Nolan) in 4m: rb_infra_events: outbox publish on Tx, Postgres + memory drivers, relay (SKIP LOCKED, after_commit wake + 1 s poll), listen::<T>, retention sweep schedule
