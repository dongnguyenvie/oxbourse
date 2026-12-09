---
title: OXB-14.38 run test shutdown passes the budget on a dead database
id: OXB-14.38
kind: phase
plan: OXB-14
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P2
owner:
branch:
blocked_by: []
specs: [ENG-575]
created: 2026-12-10
updated: 2026-12-10
order: 38
---

# OXB-14.38 run test shutdown passes the budget on a dead database

Plan: [OXB-14](./plan)

## Goal

`cargo test -p oxb_app --test run` passes again: with the database down, shutdown ends inside `SHUTDOWN_TIMEOUT_MS`.

## Spec

ENG-575. Since master was merged into plan/oxb-14, `run_boots_and_shuts_down` fails with `past SHUTDOWN_TIMEOUT_MS: ~6.0s` (memory drivers, dead database, workers on). Timings: the `queue` step uses its whole share (~1.9 s, a running job is waiting for a connection), then `db` close times out (~2 s): a database connect attempt is still running (`lazy_db` `acquire_timeout` 5 s). Aborting module `background()` tasks at the signal did not help. Not caused by OXB-14.15.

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
