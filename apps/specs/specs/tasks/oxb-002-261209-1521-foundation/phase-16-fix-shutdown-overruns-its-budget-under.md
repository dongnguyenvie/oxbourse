---
title: "OXB-2.16 Fix: shutdown overruns its budget under a full workspace run"
id: OXB-2.16
kind: phase
plan: OXB-2
status: todo
area: rust
model: haiku
brainstorm: no
priority: P0
owner:
branch:
blocked_by: []
fixes: OXB-2.13
specs: [SEC-1, OSS-1, EXC-21, OBS-1]
created: 2026-12-10
updated: 2026-12-10
order: 16
---

# OXB-2.16 Fix: shutdown overruns its budget under a full workspace run

Plan: [OXB-2](./plan) · found by [OXB-2.13](./phase-13-test-phase-0-contract-suites-and)

## Bug

- Failing test: cargo test --workspace, then oxb_app --test run
- Expected: stopped within the shutdown budget (about 2.5 s)
- Actual: run_boots_and_shuts_down shuts down past SHUTDOWN_TIMEOUT_MS (6.0 s) about half the time in a full workspace run, and passes alone: 6.0 s: some step ran to the deadline; not reproduced on a quiet machine

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-2.13.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-2.13 reruns the tests -->

## Notes

Not reproduced yet. Tried on origin/master and on plan/oxb-9: the test alone on a fresh database (2.3 to 3.5 s, 14 runs), after a full `cargo test --workspace` on the same database (4 runs each), under eight busy loops, and next to three looping DB suites; every run passed. So the cause is still open. Where a 6.0 s result can come from (everything past the signal is bounded by one deadline of SHUTDOWN_TIMEOUT_MS, so a step that runs to it ends the run at 6.0 s): the db close (a sqlx pool waits for every checked-out connection, so a task that is not stopped by the abort, such as a detached `tokio::spawn`, holds it up; plan 9's copy mirroring spawns batch tasks detached in `run_dispatch`), the queue step (jobs in flight), the relay batch, or http connections still open. The test now prints the shutdown log lines when it overruns, so the next failure names the step; fix that step, not the timeout.

## Log
