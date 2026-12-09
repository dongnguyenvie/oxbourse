---
title: OXB-10.3 Hedge mode with positionSide
id: OXB-10.3
kind: phase
plan: OXB-10
status: done
area: rust
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-10-3
blocked_by: [OXB-10.1]
specs: [RSK-53]
created: 2026-12-09
updated: "2026-12-09"
order: 3
started: "2026-12-09"
finished: "2026-12-09"
minutes: 20
---

# OXB-10.3 Hedge mode with positionSide

Plan: [OXB-10](./plan)

## Goal

Two positions per symbol.

## Spec

RSK-53; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/migrations/20261210030300_futures_position_side.sql`;
  `apps/rust-api/crates/modules/futures/src/{domain/hedge.rs,infra/hedge.rs,app/hedge.rs,app/get_futures_position_mode.rs,app/set_futures_position_mode.rs,http/get_futures_position_mode.rs,http/set_futures_position_mode.rs}`;
  `apps/rust-api/crates/app/src/risk/hedge.rs`
- Modify: `apps/specs/specs/oxbourse/futures.md` (FUT-2, FUT-11, RSK-31, RSK-53);
  `apps/specs/specs/oxbourse/trading-api.md` (XAP-36);
  `apps/rust-api/crates/modules/futures/src/{domain/mod.rs,infra/mod.rs,app/mod.rs,app/view.rs,app/streams.rs,app/place_futures_order.rs,app/projector.rs,app/risk_loop.rs,app/set_futures_leverage.rs,app/adjust_futures_margin.rs,app/list_futures_positions.rs,app/admin_futures_positions.rs,app/data.rs,http/mod.rs,http/schemas.rs,http/streams.rs,http/place_futures_order.rs,http/adjust_futures_margin.rs,http/compat/trade.rs,http/compat/shape.rs,http/compat/stream.rs}`;
  `apps/rust-api/crates/app/src/risk/mod.rs`;
  `apps/rust-api/crates/modules/users/src/domain/registry.rs` (the new member table, ENG-129)

## Steps

1. `pnpm gen rust:migration futures position_side` (renamed to the plan-unique
   `20261210030300`): `futures_position_modes` (member, `dual_side`), `position_side` on
   `futures_positions` (now the key with member and symbol; `long` ≥ 0, `short` ≤ 0) and on
   `futures_orders`, every existing row `both`.
2. `pnpm gen rust:operation futures getFuturesPositionMode get /futures/position-mode` and
   `… setFuturesPositionMode put /futures/position-mode`: the mode, a change refused with an open
   position or order.
3. Domain `PositionSide`, `order_side_for_mode`, `hedge_split`; infra side-aware position
   queries (`lock_position_side`, `set_position_side`, `position_on`) with the one-way ones
   delegating to side `both`; `app/hedge.rs` locks and writes the row of a side.
4. `placeFuturesOrder` (`place_futures_order_on`) and `adjustFuturesMargin` take `positionSide`;
   a hedge close is reduce-only; `setFuturesLeverage` sets both sides; the projector settles on the
   order's side (race split), liquidations on the side the order closes, funding on the side of
   its direction; FUT-10 per side.
5. Risk service: a liquidator per hedge side; funding sees hedge positions.
6. Bodies, frames and compat (`positionSide`, `positionSide/dual`, `positionRisk`, `ps`).
7. Spec RSK-53 written out; FUT-2, FUT-11, RSK-31, XAP-36.

## Acceptance

- [x] A member in hedge mode holds a long and a short position per symbol, each isolated, and an
      order names the side it trades (RSK-53).
- [x] A closing order is reduce-only on its side; a fill never flips a hedge position.
- [x] One-way mode stays the default and behaves as before (side `both` everywhere).
- [x] Liquidation and funding run per hedge side.
- [x] Native and compat APIs read and set the mode and carry `positionSide`.

## Gates

- [x] `pnpm gates:rust`; also `check:migrations`, `check:schema-names`, `check:user-data`,
      `check:enums`, `lint:spec` (0 duplicates); `pnpm --filter web check-types` still passes.

## Notes

- Shared type changes for the integrator (10.2 cross margin runs on the same files):
  `futures_positions` primary key is now (member, symbol, `position_side`); `PositionRow`,
  `OrderRow`, `NewOrderRow` gain `position_side`; `FuturesPosition` and `FuturesOrder` gain
  `position_side: PositionSide`; `infra::lock_position` / `set_position` / `position` are the
  `both` side (new `*_side` / `position_on` take a side); `UseCases::open_positions` now returns
  one-way rows only and `open_hedge_positions` the hedge rows; `reduce_only_excess` became
  `reduce_only_excess_on` (takes the side); `settle_side` returns the order's side too;
  `LiqSymbol` gains `hedge`. Cross margin should key its account view on (member, side).
- Kept unchanged for the tests (OXB-10.6): `PlaceFuturesOrderInput`, `SetFuturesLeverageInput`,
  `FundingPayment`; the side comes through `place_futures_order_on`.
- Not in this ticket: conditional orders, `closePosition` and attached TP/SL in hedge mode are
  refused (`VALIDATION_FAILED` on `body.type`); the trigger book is keyed by member. Compat
  `userTrades` still prints `positionSide` `BOTH` (trades do not store the side). A hedge
  liquidation's `CancelAll` cancels the member's orders on both sides of the symbol.
- A mode change is `VALIDATION_FAILED` (no new error code, so no core/web change); compat maps it
  to `-4068`.
- For OXB-10.5: `getFuturesPositionMode` / `setFuturesPositionMode`, `positionSide` on orders,
  positions, `adjustFuturesMargin` and the `positions` frame.
- For OXB-10.6: worth tests on the mode lock, a hedge close resized to its side, the race split
  (`…:rest` ledger key), the liquidation side, funding keys per side, leverage on both sides.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 20m: hedge mode: futures_position_modes and position_side on positions and orders; get/setFuturesPositionMode; positionSide on orders, margin, positions and frames; hedge close reduce-only, race split; leverage on both sides; liquidator per hedge side; funding per side; compat positionSide/dual, positionRisk, ps; RSK-53 spec
