---
title: "OXB-14.1 Spot placement: an unknown append keeps the hold; stale pending orders are swept"
id: OXB-14.1
kind: phase
plan: OXB-14
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-14-1
blocked_by: []
specs: [SPT-14, SPT-11, SPT-27, LED-10, LED-11, EXC-26]
created: 2026-12-09
updated: "2026-12-09"
order: 1
started: "2026-12-09"
finished: "2026-12-09"
minutes: 18
---

# OXB-14.1 Spot placement: an unknown append keeps the hold; stale pending orders are swept

Plan: [OXB-14](./plan)

## Goal

An order is never released while its command may be on the engine log, and no order or hold can stay `pending` forever; the hold reference has one definition.

## Spec

SPT-14, SPT-11, SPT-27, LED-10, LED-11, EXC-26; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P0** `apps/rust-api/crates/modules/spot/src/app/place_spot_order.rs:112-116`: any `Err` from `matching.place` runs `reject_unsent(id, "engine_unavailable")`, which releases the hold (`:270-281`). The JetStream append (`apps/rust-api/crates/infra/eventlog/src/jetstream.rs:138-144`) also returns `Err` when only the ack wait fails, so the command can be stored. The engine then rests an unfunded order; at its first fill `trade_entry` asks for `Hold("spot:order:N")` and `apps/rust-api/crates/modules/ledger/src/app/writer.rs:287` fails `no open hold`, and the writer retries the same record forever: settlement of the whole shard stops.
- **P1** `place_spot_order.rs:90-118`: the order row and hold commit before the append, outside any outbox, and nothing sweeps `pending` orders without a `command_seq`. A crash between `tx.commit()` and the append leaves funds `locked` forever (reconciliation LED-53 does not see it: hold and locked balance agree). `set_command_seq` (`:119`) also runs outside a transaction, and the projector finds rejects by it (`apps/rust-api/crates/modules/spot/src/app/projector.rs:155`).
- **P3** `projector.rs:153-157` stores `"unknown_symbol"` for `Outcome::Malformed` too, while the API path (`place_spot_order.rs:144-147`) stores `"malformed"`.
- **P2** The hold reference is written three times: `apps/rust-api/crates/modules/spot/src/domain/mod.rs:21` (`hold_reference`), `apps/rust-api/crates/app/src/matching/ledger.rs:35` (a second `hold_reference`) and inline `format!("spot:order:{id}:release")` at `place_spot_order.rs:276`. Settlement depends on the copies matching (ENG-583).

## Expected

A failed append is "unknown": keep the hold and the `pending` row; the projector (or a sweeper after a timeout, which first reads the log for the message id `spot.place.<orderId>`) decides reject-and-release. Record `command_seq` atomically with the outcome or make the projector find a reject by order id. Map each outcome to its own reason. One `hold_reference` in `oxb_mod_spot` (or its port), used by the ledger adapter. Write the rule (sweeper timeout, unknown-append handling) into SPT-14 in the same commit.

## Files owned

- Modify: `apps/rust-api/crates/modules/spot/src/app/place_spot_order.rs`, `apps/rust-api/crates/modules/spot/src/app/projector.rs`, `apps/rust-api/crates/modules/spot/src/domain/mod.rs`, `apps/rust-api/crates/modules/spot/src/infra/mod.rs`, `apps/rust-api/crates/app/src/matching/ledger.rs` (use the one `hold_reference`), `apps/specs/specs/oxbourse/spot.md`
- Create: `apps/rust-api/crates/modules/spot/src/app/sweep_pending_orders_job.rs` (`pnpm gen rust:job spot sweep-pending-orders`)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).
- [x] Finding 4 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm format:check`
## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 18m: Unknown append keeps hold + pending (202); spot.sweep-pending-orders resolves stale pending orders under the projector cursor lock; one hold_reference/release_key; per-outcome reasons; SPT-14 updated; crates/app/tests/spot_flows.rs (fails before, passes after). Outside Files owned: Matching::head (app/mod.rs, adapters/spot_matching.rs), job registration (lib.rs, domain/jobs.rs). Residual: an append delivered >60 s late (client reconnect buffer) could still rest an order the sweep released.
