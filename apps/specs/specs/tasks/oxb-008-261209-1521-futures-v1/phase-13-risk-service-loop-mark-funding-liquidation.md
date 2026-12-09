---
title: "OXB-8.13 Risk service loop: mark, funding, liquidation wiring"
id: OXB-8.13
kind: phase
plan: OXB-8
status: in-progress
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-8-13
blocked_by: [OXB-8.7]
specs: [FUT-1, RSK-1, RSK-20, RSK-30]
created: 2026-12-09
updated: "2026-12-09"
order: 13
started: "2026-12-09"
started_at: "2026-12-09T12:39:28.758Z"
---

# OXB-8.13 Risk service loop: mark, funding, liquidation wiring

Plan: [OXB-8](./plan)

## Goal

The risk service runs: mark ticks reach the risk state and the liquidator, funding posts balanced
ledger entries that move position margins with them, liquidation fills settle to the insurance fund,
and stop / TP/SL orders, leverage re-holds and FUT-10 excess cancels work.

## Spec

FUT-1, FUT-3, FUT-7, FUT-8, FUT-10, RSK-1, RSK-10, RSK-20..27, RSK-30..33; new rules take the next
free ids on the merged branch (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/app/src/risk_loop/**` (or files beside the risk service), futures
  module app files for triggers and liquidation settlement
- Modify: `apps/rust-api/crates/app/src/service.rs` (risk service), `apps/rust-api/crates/app/src/funding/mod.rs`,
  `apps/rust-api/crates/app/src/adapters/futures_*.rs`, `apps/rust-api/crates/modules/futures/**`,
  `apps/rust-api/crates/app/src/config*` (`LIQ_FEE_BPS`, `LIQ_PARTIAL_BPS`),
  `apps/specs/specs/oxbourse/futures.md`

## Steps

1. Base `origin/task/oxb-8-7`; merge `origin/plan/oxb-8` when it has OXB-8.7 (merge, never rebase).
2. Risk service loop: `run_mark` (mark ticks from the index into the risk state), `run_funding` with a
   `FundingPositions` over `futures_positions`; `FundingDecoder` registered with a ledger-writer so a
   funding payment posts a balanced entry and moves `futures_positions.margin` with it.
3. Liquidation: `Liquidator::on_mark` fed by mark ticks, liquidation commands into `cmd.perp`,
   `on_order_ended`, `settle_liquidation_fill` posting one `liquidation` entry per fill (the projector
   no longer skips them), RSK-22 reduce-only pause on an insurance shortfall, `LIQ_FEE_BPS` /
   `LIQ_PARTIAL_BPS` config, gateway order ids below bit 63.
4. Orders: stop / stop-limit / TP/SL through `TriggerBook` (FUT-3, FUT-7, FUT-8); re-hold open orders
   after `setFuturesLeverage` (RSK-10); FUT-10 reduce-only excess cancels.
5. Spec: rules not yet written take the next free RSK/FUT/MKD ids on the merged branch.

## Acceptance

- [ ] Mark ticks reach the risk state and the liquidator; funding posts every 8 h with balanced
      entries and margins equal to the ledger (RSK-30..33).
- [ ] Liquidation orders run through `cmd.perp`, each fill posts one balanced `liquidation` entry, a
      shortfall pauses the symbol reduce-only (RSK-20..27).
- [ ] Stop / TP/SL trigger on mark or last, leverage changes re-hold open orders, excess reduce-only
      orders are cancelled (FUT-3, FUT-7, FUT-8, FUT-10, RSK-10). Integer money only, replayable.

## Gates

- [ ] `pnpm gates:rust`, `pnpm lint:spec` 0 duplicates; no tests (OXB-8.12).

## Notes

- Tests belong to OXB-8.12.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
