---
title: "OXB-15.1 Futures placement: an unknown append keeps the hold; stale pending orders are swept"
id: OXB-15.1
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-15-1
blocked_by: []
specs: [FUT-12, FUT-13, LED-10, SPT-14]
created: 2026-12-10
updated: "2026-12-10"
order: 1
started: "2026-12-10"
finished: "2026-12-10"
minutes: 16
---

# OXB-15.1 Futures placement: an unknown append keeps the hold; stale pending orders are swept

Plan: [OXB-15](./plan)

## Goal

A futures order whose append outcome is unknown keeps its hold and its `pending` row until the log or a sweeper decides, as spot does after OXB-14.1; no fill can reach a released hold and stop the shard's projector.

## Spec

FUT-12, FUT-13, LED-10, SPT-14; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P0** `apps/rust-api/crates/modules/futures/src/app/place_futures_order.rs:200-213` calls `reject_unsent(id, "engine_unavailable")` on any `matching.place` error, and `apps/rust-api/crates/app/src/adapters/futures_matching.rs:40-48` maps every event-log error (including a lost ack after the command was stored) to `down`. The stored command still rests and fills; `projector.rs:839-840` posts `Hold → locked` on the released hold, the ledger answers "hold … is not open" (`ledger/src/app/ledger.rs:385`, a 5xx, not permanent) and the record is retried forever: settlement stops for every perp symbol of the shard, liquidation fills included. `answer(...).await?` at `:229` also turns a placed order into a 503; `projector.rs:243` stores `unknown_symbol` for `Malformed`.
- **P1** No sweeper: a crash between `tx.commit()` in `insert_with_hold` (`place_futures_order.rs:427`) and the append leaves the order `pending` with its margin locked forever; `set_command_seq` (`:214`) runs outside the transaction and `projector.rs:242` (`pending_by_command`) finds a bookless reject only by `command_seq`, so an `UnknownSymbol` answer read before it never releases the hold. Spot has `sweep_pending_orders_job`; futures has none.

## Expected

Same rule as SPT-14 after OXB-14.1: a failed or unknown append keeps the hold and answers `pending` (202); a timed-out `answer` returns the stored order, not an error; a sweeper releases a `pending` order only after the log proves it was never stored (or after the late-command guard of OXB-14.32); `Malformed` gets its own reject reason. Write the rule into FUT-12.

## Files owned

- Modify: `apps/rust-api/crates/modules/futures/src/app/place_futures_order.rs`, `apps/rust-api/crates/modules/futures/src/app/projector.rs` (pending/reject paths only), `apps/rust-api/crates/app/src/adapters/futures_matching.rs`, `apps/rust-api/crates/modules/futures/src/infra/` (order status helpers)
- Create: `apps/rust-api/crates/modules/futures/src/app/sweep_pending_orders_job.rs` (`pnpm gen rust:job futures sweep-pending-orders`)
- Modify: `apps/specs/specs/oxbourse/futures.md` (FUT-12)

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
- 2026-12-10 in-progress → done (Dong Nguyen) in 16m: futures place keeps the hold on an unknown append (202), PlaceUntil deadline (FUTURES_PLACE_TTL_S), futures.sweep-pending-orders, malformed reason; FUT-12; migration 20261210201501; DB tests: futures_pending_flows 3/3, futures_flows 18/18, copytrading_flows 12/12, oxb_app+futures+config 187 passed 0 failed
