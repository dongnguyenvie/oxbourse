---
title: "OXB-15.2 Futures risk service: a liquidation in flight is never stuck; no lock across I/O"
id: OXB-15.2
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-15-2
blocked_by: [OXB-15.1]
specs: [RSK-24, RSK-28]
created: 2026-12-10
updated: "2026-12-10"
order: 2
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-15.2 Futures risk service: a liquidation in flight is never stuck; no lock across I/O

Plan: [OXB-15](./plan)

## Goal

A liquidation episode whose commands were not appended, or whose order end was missed, is retried or cleared; one slow symbol does not hold the liquidation state of every other.

## Spec

RSK-24, RSK-28; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P0** `apps/rust-api/crates/modules/futures/src/app/risk_service.rs` `follow_marks`: `liquidator.on_mark_with(...)` marks the episode `in_flight: Some(order_id)` (`apps/rust-api/crates/engines/risk/src/liquidation.rs:302`), then several `?` awaits run before the close is appended (`expire_member_triggers`, `insurance_balance`, `decisions.append`, `append_liquidation`, `risk_service.rs:383-435`). `in_flight` is cleared only by `follow_ends`, which restarts from `last_seq + 1` (`:661`) after any error (e.g. a `run_triggers` failure at `:692`), so order ends written during the gap are lost. Afterwards every tick skips the member (`liquidation.rs:251`, `if episode.is_some_and(|e| e.in_flight.is_some()) { continue; }`) until a restart, while its losses grow onto the insurance fund.
- **P2** `risk_service.rs:338`: `follow_marks` holds `state.lock()` across DB and log awaits, ADL and triggers; `follow_ends` waits on the same lock, so one slow symbol delays liquidation for all.

## Expected

Commit episode state only after its commands are appended (or roll it back on error); `follow_ends` resumes from a stored cursor, not the log end; an `in_flight` order with no end after a bound is re-read from the order table. Take the lock only around the state mutation. Write the recovery into RSK-28.

## Files owned

- Modify: `apps/rust-api/crates/modules/futures/src/app/risk_service.rs`, `apps/rust-api/crates/modules/futures/src/app/risk_service_adl.rs`, `apps/rust-api/crates/modules/futures/src/app/risk_service_hedge.rs`, `apps/rust-api/crates/engines/risk/src/liquidation.rs`, `apps/specs/specs/oxbourse/futures.md` (RSK-28)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: follow_marks: episode undone when no command went out, unknown close appended again next tick; follow_ends: stored per-shard cursor, an order whose close record is read is freed; lock only around state mutation; RSK-28 Recovery
