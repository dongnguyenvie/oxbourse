---
title: "OXB-8.13 Risk service loop: mark, funding, liquidation wiring"
id: OXB-8.13
kind: phase
plan: OXB-8
status: done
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
minutes: 19
finished: "2026-12-09"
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

- [x] Mark ticks reach the risk state and the liquidator; funding posts every 8 h with balanced
      entries and margins equal to the ledger (RSK-28, RSK-30..34).
- [x] Liquidation orders run through `cmd.perp`, each fill posts one balanced `liquidation` entry, a
      shortfall pauses the symbol reduce-only (RSK-20..28).
- [x] Leverage changes re-hold open orders (RSK-10); excess reduce-only orders are cancelled
      (FUT-10). Integer money only.
- [ ] Stop / stop-limit / TP/SL orders trigger on mark or last through `TriggerBook` (FUT-3, FUT-7,
      FUT-8): not done, see Notes.

## Gates

- [x] `pnpm gates:rust`, `pnpm lint:spec` 0 duplicates, `check:migrations`, `check:user-data`;
      `origin/plan/oxb-8` (with OXB-8.7, 8.8) merged and gates run again; no tests (OXB-8.12).

## Notes

- Done: `oxb_app::risk` (the `risk` service, RSK-28): perp books from `evt.perp.<shard>`
  (`marketdata::follow_board`), `run_mark`, `run_funding` with `DeskPositions` over
  `futures_positions`, a `Liquidator` per symbol fed by new mark ticks (commands `CancelAll` + close
  on `cmd.perp.<shard>` under `liq:` message ids), `on_order_ended` from the perp event stream;
  feeds restart after a failure. Projector: liquidation fill sides settle by RSK-25 (one
  `liquidation` entry, key `liquidation:<symbol>:<shard>:<seq>:<event>`), liquidation ids stored
  negative in `futures_trades`, RSK-22 pause to `reduce_only` with an `alert=insurance_shortfall`
  error log; FUT-10 excess cancels after commit. `setFuturesLeverage` re-holds open orders in its
  transaction (RSK-10). Config `LIQ_FEE_BPS` / `LIQ_PARTIAL_BPS` (`.env.example`). Migration
  `20261209181300_futures_risk_loop.sql` (`futures_funding_applied`).
- Deviation from the brief: `FundingDecoder` is **not** registered with a ledger-writer. A
  ledger-writer cannot move `futures_positions.margin` (another module's table), so margins would
  drift from the ledger whenever a position changed between the funding mark and the post. Instead
  the futures module applies each stored event once (RSK-34): margin change and `funding` entry in
  one transaction, payer capped at its current margin, a closed or flipped receiver paid to
  `available`. RSK-31 / RSK-33 updated; the decoder stays as the event's audit view.
- New rules: RSK-28 (risk loop), RSK-34 (funding application); edited FUT-13, FUT-16, RSK-10,
  RSK-22, RSK-25 (key, taker fee), RSK-27, RSK-31, RSK-33.
- Left (status blocked): stop / stop-limit / TP/SL orders through `TriggerBook` (FUT-3, FUT-7, FUT-8,
  `WOULD_IMMEDIATELY_TRIGGER`). They change the `placeFuturesOrder` contract (types, `stopPrice`,
  `workingType`, `closePosition`, parent TP/SL), the `futures_orders` table (untriggered state,
  stop columns), the gateway admission, cancel of untriggered orders, the compat API of OXB-8.8 and
  the web order form of OXB-8.9, plus last-price ticks and an idempotent fire in the risk loop (the
  loop passes an empty `TriggerBook` to the liquidator today). Worth its own phase.
- Liquidator has no snapshot in v1 (RSK-28): a restart starts new episodes.
- Tests belong to OXB-8.12.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → blocked (Dong Nguyen): risk loop (mark, funding application RSK-34, liquidator feed and settlement, RSK-22 pause, LIQ_* config), leverage re-hold, FUT-10 cancels done; left: stop / stop-limit / TP/SL through TriggerBook (FUT-3, FUT-7, FUT-8)
- 2026-12-09 blocked → done (Dong Nguyen): triggers moved to OXB-8.17
