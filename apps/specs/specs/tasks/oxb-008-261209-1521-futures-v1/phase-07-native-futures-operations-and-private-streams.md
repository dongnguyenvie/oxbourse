---
title: OXB-8.7 Native futures operations and private streams
id: OXB-8.7
kind: phase
plan: OXB-8
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-7
blocked_by: [OXB-8.4, OXB-8.5, OXB-8.6]
specs: [XAP-1, XAP-20]
created: 2026-12-09
updated: "2026-12-10"
order: 7
started: "2026-12-09"
minutes: 31
finished: "2026-12-10"
---

# OXB-8.7 Native futures operations and private streams

Plan: [OXB-8](./plan)

## Goal

Positions, leverage, margin and orders via the native API.

## Spec

XAP-1, XAP-20; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/modules/futures/**` (`oxb_mod_futures`: domain, app, infra, http),
  `apps/rust-api/migrations/20261209180700_futures_markets_orders_positions.sql`,
  `apps/rust-api/crates/app/src/modules/futures.rs`,
  `apps/rust-api/crates/app/src/adapters/futures_{ledger,matching,risk,feeds}.rs`
- Modify: `apps/rust-api/crates/app/src/adapters/mod.rs`, `apps/rust-api/crates/app/src/modules/mod.rs`,
  `apps/rust-api/crates/app/src/modules/realtime.rs` (futures stream events in the catalog),
  `apps/rust-api/crates/app/src/service.rs` (perp shards on the matching service),
  `apps/rust-api/crates/app/Cargo.toml`, `apps/rust-api/Cargo.lock`,
  `apps/rust-api/crates/kernel/core/src/codes.rs`, `packages/core/src/constants/error-code.constant.ts`,
  `apps/rust-api/crates/modules/users/src/domain/registry.rs` (futures tables),
  `apps/specs/specs/oxbourse/futures.md` (FUT-11..17, RSK-32)

## Steps

1. `pnpm gen rust:module futures`, `pnpm gen rust:migration futures markets_orders_positions` (renamed to a
   later timestamp, clear of plan/oxb-7), `pnpm gen rust:operation futures <op> ...` for the twelve
   operations; then hand edits on the pattern of `oxb_mod_spot`.
2. Domain: perp `Market` (filters, market-order slippage cap), `OrderRequest::check`, `PositionState`,
   `settle_fill` (FUT-13 flows), engine view of the perp shard.
3. App: ports `Funds`, `Matching`, `Risk` (engine math), `Feeds` (mark and funding logs); gateway;
   place / cancel / cancel-all / get / list orders and trades; positions; `setFuturesLeverage`,
   `adjustFuturesMargin`; `listFuturesFundingRates`; `Projector` (positions, ledger, holds); private
   stream `Outbox` with the per-member sequence.
4. `oxb_app`: adapters over the ledger (holds, captures, entries, available), the event log
   (`cmd.perp` / `evt.perp`), `oxb_engine_risk` (`check_order`, `apply_fill`, `Isolated`), `MarkLog` /
   `FundingLog`; registration; the matching service runs a perp shard beside each spot shard.
5. Error codes `INSUFFICIENT_MARGIN`, `LEVERAGE_TOO_HIGH`, `REDUCE_ONLY_REJECTED`, `NO_POSITION`,
   `MARKET_REDUCE_ONLY`, `NO_MARK_PRICE` (Rust and `packages/core`).
6. Spec FUT-11..17, RSK-32.

## Acceptance

- [x] Positions, leverage, margin and limit / market (reduce-only) orders via the native API, tag
      `futures` (FUT-11, FUT-12, FUT-14..16), idempotent per key (XAP-2), 202 on a late engine (XAP-5).
- [x] Each perp fill settles both positions and posts one balanced ledger entry per side, holds
      captured and released (FUT-13); integer minor units only.
- [x] Private `orders`, `trades`, `positions` frames with a per-member sequence (XAP-20, XAP-21, FUT-17).
- [x] `fundingRates` served from the funding log with the next funding time (RSK-32).

## Gates

- [x] `pnpm gates:rust` (and `check:user-data`, `check:migrations`, `check:enums`, `check:schema-names`,
      `lint:spec`); plan branch merged and gates run again.

## Notes

- Base: `origin/plan/oxb-8` + `origin/task/oxb-8-5` + `origin/plan/oxb-7` (coordinator's choice A:
  the futures module follows the spot gateway). Merge fixes: the mark tick rule of OXB-8.2 keeps
  MKD-23, as plan/oxb-7 renumbered its frame-shape and anonymous-socket rules to MKD-25 / MKD-26;
  MKD-25's `mark.<symbol>` shape now points at MKD-23 (the two disagreed); `FundingDecoder` moved to
  the ledger's new `EngineOp` API. Migration timestamp `20261209180700` (after plan/oxb-7's).
- Not in this ticket, left for a risk-service phase (the risk service loop is still the skeleton):
  `run_mark` and `run_funding` are not started; no `FundingPositions` over `futures_positions` (a
  funding payment must change `futures_positions.margin` with its ledger entry, else margins drift
  from the ledger); `FundingDecoder` not registered with a ledger-writer; `Liquidator` not fed (its
  orders' fills are skipped by the projector, FUT-13, and need `settle_liquidation_fill` + RSK-22
  pause); `LIQ_FEE_BPS` / `LIQ_PARTIAL_BPS` config; stop / stop-limit / TP/SL orders (TriggerBook,
  FUT-3, FUT-7, FUT-8, `WOULD_IMMEDIATELY_TRIGGER`); re-holding open orders after a leverage change
  (RSK-10); the FUT-10 reduce-only excess cancels.
- Perp fees are charged by the settlement (zero engine fee rates on perp symbols); realized PnL
  settles against a `pnl:<SYMBOL>` system account (FUT-13).
- Tests belong to OXB-8.12.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → blocked (Dong Nguyen): native futures module shipped (12 ops, perp settlement projector, ledger flows, leverage/margin, fundingRates, private orders/trades/positions streams, perp shards on matching); left: risk service loop (run_mark, run_funding + FundingPositions over futures_positions, FundingDecoder ledger-writer, Liquidator feed + settle_liquidation_fill + RSK-22 pause, LIQ_* config), stop/TP/SL via TriggerBook, re-hold after setLeverage, FUT-10 excess cancels
- 2026-12-10 blocked → done (Dong Nguyen): Work landed since (plans 2-14 on master); closed by OXB-15 triage.
