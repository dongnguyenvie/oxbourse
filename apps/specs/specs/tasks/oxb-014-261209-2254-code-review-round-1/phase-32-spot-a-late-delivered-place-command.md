---
title: "OXB-14.32 Spot: a late-delivered place command must never rest after the sweep released its hold"
id: OXB-14.32
kind: phase
plan: OXB-14
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-14-32
blocked_by: [OXB-14.1]
specs: [SEC-9, LED-20, SPT-14, ENG-592]
created: 2026-12-09
updated: "2026-12-09"
order: 32
started: "2026-12-09"
finished: "2026-12-09"
minutes: 15
---

# OXB-14.32 Spot: a late-delivered place command must never rest after the sweep released its hold

Plan: [OXB-14](./plan)

## Goal

A place command delivered after the sweep released its order's hold is rejected by the engine,
never rested: the command carries a deadline, the engine compares it with the record's log time
(data in the log only, so a replay gives the same result), and the sweep releases only orders
whose deadline (plus the clock skew margin) has passed.

## Spec

SPT-14 (deadline, sweep), SPT-12 (`expired` reject reason), SPT-23 / SPT-24 (`PlaceUntil` record,
record log time); `SPOT_PLACE_TTL_S` in the engine wiring of SPT-14.

## Files owned

- Create: `apps/rust-api/migrations/<ts>_spot_place_deadline.sql`
- Modify: `apps/specs/specs/oxbourse/spot.md`; `apps/rust-api/.env.example`;
  `crates/infra/eventlog` (`Record::at_ms`, memory and jetstream drivers);
  `crates/engines/matching` (`ShardCommand::PlaceUntil`, `RejectReason::Expired`, codec, shard);
  `crates/app/src/matching/shard.rs`; `crates/app/src/adapters/spot_matching.rs`;
  `crates/kernel/config` (`SPOT_PLACE_TTL_S`); `crates/modules/spot` (domain, infra, gateway
  place, sweep, projector note, wiring); `crates/app/tests/spot_flows.rs`.

## Steps

1. `pnpm gen rust:migration spot place_deadline`: `spot_orders.place_deadline timestamptz NOT NULL`
   (existing rows: `created_at + 60 s`).
2. Event log: every `Record` carries `at_ms`, the time the log stored it (memory: its clock,
   injectable; JetStream: the message's stream timestamp), so a replay reads the same value.
3. Engine: `ShardCommand::PlaceUntil { symbol, order, deadline_ms }` (command tag 2, format
   `0xC1` unchanged); `Shard::apply` and the service router take the record's `at_ms`; a record
   stored after its deadline gives `OrderRejected { reason: Expired }` alone, the book untouched.
4. Config `SPOT_PLACE_TTL_S` (default 30, > 0). The gateway writes `place_deadline = now + TTL`
   (ms) with the order and appends `PlaceUntil` with it.
5. Sweep: a `pending` order is resolved only when `place_deadline + PLACE_CLOCK_SKEW` (5 s) is
   before now; the projector's reject of an order already rejected is a no-op (`close` is guarded
   on open statuses; the ledger-writer's release finds no open hold).
6. Postgres flow test in `spot_flows.rs`: the append is held back, the sweep releases the order,
   the command is delivered late; the engine answers `Expired`, nothing rests, the balance stays
   whole (fails before the change: the order rests unfunded).
7. Spec SPT-12, SPT-14, SPT-23, SPT-24.

## Acceptance

- [x] A place command stored after its deadline is rejected by the engine (`expired`), on the
      live service and on replay alike.
- [x] The sweep never releases an order before its deadline plus the skew margin.
- [x] The late-delivery flow test passes; it fails without the deadline.

## Gates

- [x] `pnpm gates:rust`, `pnpm lint:spec`, `cargo test` of the touched crates (Postgres test with
      `TEST_DATABASE_URL`).

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 15m: PlaceUntil carries created_at + SPOT_PLACE_TTL_S; the engine rejects (deadline_passed) a record stored after it, on log time only; the sweep waits for deadline + 5 s skew; spot_flows late-delivery test fails before (Accepted, Rested), passes after
