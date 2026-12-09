---
title: "OXB-8.3 Margin: order margin, leverage, add/remove margin, free collateral"
id: OXB-8.3
kind: phase
plan: OXB-8
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-3
blocked_by: [OXB-8.1]
specs: [FUT-5, RSK-3, RSK-10, RSK-12]
created: 2026-12-09
updated: "2026-12-09"
order: 3
started: "2026-12-09"
finished: "2026-12-09"
minutes: 7
---

# OXB-8.3 Margin: order margin, leverage, add/remove margin, free collateral

Plan: [OXB-8](./plan)

## Goal

Margin checks gate orders and transfers.

## Spec

FUT-5, RSK-3, RSK-10, RSK-12; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/engines/risk/src/margin.rs`
- Modify: `apps/rust-api/crates/engines/risk/src/lib.rs` (module, exports, error variants),
  `apps/rust-api/crates/engines/risk/Cargo.toml` (description comment),
  `apps/specs/specs/oxbourse/futures.md` (RSK-6, RSK-7, RSK-10, RSK-11, RSK-13, worked examples)

## Steps

1. No `pnpm gen` target covers an engine crate; `src/margin.rs` is written by hand in the strict
   profile of the crate (OXB-8.1).
2. `Leverage`, `Bracket`, `MarginTiers` (validated bracket table, continuous maintenance margin,
   v1 single bracket 20× / 0.5 %), `initial_margin`, `fee_on`.
3. `opening_lots`, `OrderRequest`, `order_margin`, `check_order` (FUT-5, RSK-7), `free_collateral`
   (RSK-12).
4. `Isolated` (position, margin, leverage): `margin_ratio`, `set_leverage`, `add_margin`,
   `removable_margin`, `remove_margin`, `liquidation_price`, `bankruptcy_price` (RSK-3, RSK-10,
   RSK-11, RSK-13).
5. Spec: RSK-6, RSK-7, RSK-10 (detailed), RSK-11, RSK-13 and a table of worked numeric examples.

## Acceptance

- [x] Integer minor units only, every division against the member (EXC-11), no floats.
- [x] Order margin = initial margin of the opening lots + taker fee; refused above free
      collateral or the bracket's leverage (FUT-5, RSK-7).
- [x] Leverage change, add and remove margin with the floors of RSK-10 / RSK-11; free collateral
      (RSK-12).
- [x] Liquidation price agrees tick for tick with the margin-ratio test; bankruptcy price (RSK-13).

## Gates

- [x] `pnpm gates:rust`; plan branch merged and gates run again.

## Notes

- Branched from `origin/task/oxb-8-1` (the plan branch did not yet hold OXB-8.1).
- New `RiskError` variants: `InvalidLeverage`, `LeverageTooHigh`, `InsufficientMargin`,
  `NoPosition`, `ZeroAmount`, `InvalidTiers`; API codes `INSUFFICIENT_MARGIN` (FUT-5) and
  `LEVERAGE_TOO_HIGH` (RSK-10) are mapped by OXB-8.7.
- For OXB-8.4 / 8.7: the service keeps `Isolated` per member and symbol; on a fill the opening
  lots' initial margin moves from the order hold into the position margin; re-holding open orders
  after `setLeverage` is the service's job (RSK-10). `bankruptcy_price` is ready for OXB-8.5.
- Table tests of the worked examples belong to OXB-8.12 (RSK-40).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 7m: oxb_engine_risk margin: Leverage, MarginTiers brackets (continuous MM), order_margin/check_order, free_collateral, Isolated set_leverage/add/remove margin, liquidation and bankruptcy price; spec RSK-6, 7, 10, 11, 13 with worked examples
