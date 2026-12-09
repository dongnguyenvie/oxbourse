---
title: OXB-8.5 Liquidation and insurance fund
id: OXB-8.5
kind: phase
plan: OXB-8
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-5
blocked_by: [OXB-8.2, OXB-8.3, OXB-8.4]
specs: [RSK-20, RSK-21, RSK-22, RSK-23, RSK-24, RSK-25, RSK-26, RSK-27]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
finished: "2026-12-09"
minutes: 6
---

# OXB-8.5 Liquidation and insurance fund

Plan: [OXB-8](./plan)

## Goal

Positions at ratio ≥ 1 are liquidated in a fixed order.

## Spec

RSK-20..23, and RSK-24..27 written here; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/engines/risk/src/liquidation.rs`
- Modify: `apps/rust-api/crates/engines/risk/src/lib.rs`, `apps/specs/specs/oxbourse/futures.md`
  (RSK-20, RSK-24..27)

## Steps

1. Pure module `liquidation.rs` in `oxb_engine_risk` (no generator covers an engine module):
   `Liquidator::on_mark` (stages partial → full → market, order by ratio then member, cancels,
   IOC at the bankruptcy price, ids with `LIQUIDATION_ORDER_BIT`), `on_order_ended`, snapshot
   `restore`; `settle_liquidation_fill` (balanced flows, fund delta, shortfall).
2. Spec RSK-24..27; RSK-20 names the stages.

## Acceptance

- [x] Same mark ticks over the same positions liquidate the same members in the same order with
  the same order ids (BTreeMap only, no clock; RSK-23, EXC-22).
- [x] Every liquidation fill's postings sum to zero and the fund's change is fee + remainder −
  covers; a cover beyond the fund is reported as a shortfall (RSK-25, RSK-26, RSK-22).

## Gates

- [x] `pnpm gates:rust`

## Notes

- Base: `task/oxb-8-4` + `task/oxb-8-2` merged (lib.rs conflict resolved: margin, orders and mark
  all exported). The plan branch renumbered the mark
  mechanics to RSK-8; RSK-24..27 were free on every branch (funding took RSK-33).
- OXB-8.7 (risk service): feed mark ticks to `Liquidator::on_mark`, append `cancel` then `close` to
  `cmd.perp.<shard>`, call `on_order_ended` on the order's end event, map `LiqAccount` to ledger
  accounts (`insurance:USDT`, `fees`, the member's futures margin, the trade PnL settlement) and
  post one `liquidation` entry per fill; on `is_shortfall` turn the symbol reduce-only and alert
  staff (RSK-22). Gateway order ids must stay below `LIQUIDATION_ORDER_BIT`.
  `LIQ_FEE_BPS` / `LIQ_PARTIAL_BPS` config and any `packages/core` constants are 8.7.
- ADL hook: `ShortfallPolicy` (v1 `PauseReduceOnly`); v2 adds an ADL variant (RSK-52).
- Tests (hand-checked cases: long 10 @ 1 000 margin 500 filled at 960 → fund +90; at 940 with fund
  50 → shortfall 60; two longs at mark 953 → member with the larger ratio first, partial then full)
  belong to OXB-8.12.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 6m: oxb_engine_risk liquidation: Liquidator on mark ticks (partial, full IOC at bankruptcy, then market; ratio order; cancels; liquidation order id bit), settle_liquidation_fill balanced flows to insurance fund with shortfall (RSK-22, ADL hook ShortfallPolicy); spec RSK-24..27
