---
title: "OXB-15.5 Futures locks: one lock order for leverage, fills, funding and ADL; margin type vs hedge orders"
id: OXB-15.5
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-5
blocked_by: [OXB-15.1, OXB-15.3, OXB-15.4]
specs: [RSK-51, LED-21, FUT-21, FUT-22, RSK-28]
created: 2026-12-10
updated: "2026-12-10"
order: 5
started: "2026-12-10"
finished: "2026-12-10"
minutes: 15
---

# OXB-15.5 Futures locks: one lock order for leverage, fills, funding and ADL; margin type vs hedge orders

Plan: [OXB-15](./plan)

## Goal

Every futures path locks orders and positions in one documented order, and a margin-type change serializes with hedge-mode orders.

## Spec

RSK-51, LED-21; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P2** `set_futures_leverage` locks the position (`apps/rust-api/crates/modules/futures/src/app/set_futures_leverage.rs:60`) then the orders (`rehold_orders` → `open_orders_for_update`, `domain/risk_loop.rs:269`); `projector.settle_side` locks the order (`projector.rs:656`) then the position (`:675`, `:740`): a leverage change during a fill of the same member and symbol can deadlock (500). `apply_funding` sorts by member only (`risk_loop.rs:170`, so a hedge member may lock `short` before `long`) while `apply_adl` sorts by (member, side) (`adl.rs:78`).
- **P2** `setFuturesMarginType` locks only the `both` row (`set_futures_margin_type.rs`, `lock_position`) plus non-flat rows (`apps/rust-api/crates/modules/futures/src/infra/margin_type.rs:31-33`, `size_lots <> 0`); a hedge order locks its flat `long`/`short` row, so both commit and the margin type flips with an open order. RSK-51: "under the row lock of the member's position".

- Added by the coordinator, three duplicate-delivery gaps OXB-15.4 left:
  - **(a)** a duplicate liquidation `CancelAll` can cancel newer member orders: `resend_unsent` appended the stage's `CancelAll` again with its close (`app/risk_service.rs`), and past the log's duplicate window the copy cancels whatever the member placed since; the projector cannot undo a cancel the book ran.
  - **(b)** gateway place commands duplicated past the event log window are not deduplicated: the copy is answered `deadline_passed` (or `duplicate_order`) and the projector's `close` ends the order still working in the book and releases its hold; a fired conditional order's plain `Place` copy may even run again.
  - **(c)** maker order rows touched by a skipped duplicate fill undercount `executed_quantity` (the book took the size, the row did not).

## Expected

One lock order (position rows by (member, symbol, side), then orders by id) everywhere, written next to LED-21 in futures.md; the margin-type change locks every side row of the member and symbol. (a) the stored `CancelAll` is never appended again; (b) a place applies once by a durable record on the order row (its idempotency key's row), a replayed place changes nothing; (c) the working order on the other side of an unsettled fill records the size the book took. DB tests for each.

## Files owned

- Modify: `apps/rust-api/crates/modules/futures/src/app/{set_futures_leverage,set_futures_margin_type,projector,adl}.rs`, `apps/rust-api/crates/modules/futures/src/infra/margin_type.rs`, `apps/rust-api/crates/modules/futures/src/domain/risk_loop.rs` (lock order parts), `apps/specs/specs/oxbourse/futures.md`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds: the projector locks the record's position rows by (member, side) and then its orders by id before it changes anything (`projector.rs` `lock_record`); trigger fires the same (`triggers.rs` `lock_decisions`); leverage locks orders right after its positions; funding sorts by (member, side); ADL locks its members' orders after its positions (FUT-21). Test `the_projector_locks_positions_before_orders`.
- [x] Finding 2 no longer holds: `setFuturesMarginType` locks the sides of the member's mode (`both`, or `long` and `short`, created flat), the mode row share-locked as placement does, then every stored side row (`margin_type.rs` `lock_open_positions`, no `size_lots <> 0` filter) (RSK-51). Test `a_margin_type_change_waits_for_a_hedge_order_on_a_flat_side`.
- [x] (a) `resend_unsent` appends the close alone (RSK-28); unit test `an_unknown_close_of_a_closed_position_is_not_appended_again` (the risk service's state is in memory, no DB involved).
- [x] (b) `futures_orders.place_seq` (migration `20261210205501`), written by the projector at the first record carrying the place; a later one is a replay (FUT-22). Test `a_place_stored_twice_never_ends_the_working_order`.
- [x] (c) the other side's working order gets `executed_quantity` / `cumulative_quote_quantity` of an unsettled fill, nothing from its hold (FUT-22). Test `a_maker_met_by_a_replayed_close_keeps_the_size_the_book_took`.

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 15m: one lock order (positions by member, symbol, side, then orders by id, then ledger) in the projector, trigger fires, leverage, funding, ADL and margin type (FUT-21); margin type locks every side row (RSK-51); a liquidation CancelAll is never appended again (RSK-28); a place applies once by futures_orders.place_seq, a replay changes nothing, the other side of an unsettled fill keeps the size the book took (FUT-22)
