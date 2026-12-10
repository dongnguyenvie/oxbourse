---
title: OXB-14.38 run test shutdown passes the budget on a dead database
id: OXB-14.38
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-14-38
blocked_by: []
specs: [ENG-599]
created: 2026-12-10
updated: "2026-12-10"
order: 38
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-14.38 run test shutdown passes the budget on a dead database

Plan: [OXB-14](./plan)

## Goal

`cargo test -p oxb_app --test run` passes again: with the database down, shutdown ends inside `SHUTDOWN_TIMEOUT_MS`.

## Spec

ENG-599. Since master was merged into plan/oxb-14, `run_boots_and_shuts_down` fails with `past SHUTDOWN_TIMEOUT_MS: ~6.0s` (memory drivers, dead database, workers on). Timings: the `queue` step uses its whole share (~1.9 s, a running job is waiting for a connection), then `db` close times out (~2 s): a database connect attempt is still running (`lazy_db` `acquire_timeout` 5 s). Aborting module `background()` tasks at the signal did not help. Not caused by OXB-14.15.

## Files owned

- Modify: `apps/rust-api/crates/app/src/{run.rs,drivers.rs}`, the job or module found

## Steps

1. Find the job (likely a scheduled job from master's wallet or futures plans) that holds or waits for a connection at shutdown.
2. Make it end when the queue stops, or cap a connection wait by the shutdown deadline, so `Pool::close` returns at once.

## Acceptance

- [ ] `cargo test -p oxb_app --test run` passes three times in a row

## Gates

- [ ] `pnpm gates:rust`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: the queue's Dispatcher spawned the handler detached, so cancelling a job at the shutdown budget left the handler waiting on the dead database (a pending connect holds the pool close); AbortOnDrop now aborts it with the call; unit test cancelling_dispatch_aborts_the_handler; oxb_app --test run passes 6 of 6
