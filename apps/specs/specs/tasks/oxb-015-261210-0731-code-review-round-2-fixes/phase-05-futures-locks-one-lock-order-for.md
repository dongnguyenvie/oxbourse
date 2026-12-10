---
title: "OXB-15.5 Futures locks: one lock order for leverage, fills, funding and ADL; margin type vs hedge orders"
id: OXB-15.5
kind: phase
plan: OXB-15
status: todo
area: rust
model: opus
brainstorm: no
priority: P2
owner:
branch:
blocked_by: [OXB-15.1, OXB-15.3, OXB-15.4]
specs: [RSK-51, LED-21]
created: 2026-12-10
updated: 2026-12-10
order: 5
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

## Expected

One lock order (position rows by (member, symbol, side), then orders by id) everywhere, written next to LED-21 in futures.md; the margin-type change locks every side row of the member and symbol.

## Files owned

- Modify: `apps/rust-api/crates/modules/futures/src/app/{set_futures_leverage,set_futures_margin_type,projector,adl}.rs`, `apps/rust-api/crates/modules/futures/src/infra/margin_type.rs`, `apps/rust-api/crates/modules/futures/src/domain/risk_loop.rs` (lock order parts), `apps/specs/specs/oxbourse/futures.md`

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

