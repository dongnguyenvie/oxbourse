---
title: OXB-10.4 ADL ranking and execution
id: OXB-10.4
kind: phase
plan: OXB-10
status: done
area: rust
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-10-4
blocked_by: [OXB-10.2]
specs: [RSK-52, RSK-54]
created: 2026-12-09
updated: "2026-12-09"
order: 4
started: "2026-12-09"
finished: "2026-12-09"
minutes: 14
---

# OXB-10.4 ADL ranking and execution

Plan: [OXB-10](./plan)

## Goal

ADL reduces opposite profitable positions when the insurance fund cannot cover a bankrupt
position (isolated, cross and hedge), and every risk decision replays from the marks it recorded.

## Spec

RSK-52 (written out: when, queue, plan, execution, quintile), RSK-54 (new: the mark set recorded
with every liquidation and ADL decision on `evt.risk_<symbol>.0`); RSK-22, RSK-26, RSK-28, RSK-51,
FUT-11, FUT-14, FUT-19 reworded (ADL replaces the v1 reduce-only pause, plan Decision).

## Files owned

- Create: `apps/rust-api/crates/engines/risk/src/adl.rs`,
  `apps/rust-api/crates/app/src/risk/adl.rs`,
  `apps/rust-api/crates/modules/futures/src/app/adl.rs`,
  `apps/rust-api/crates/modules/futures/src/domain/adl.rs`,
  `apps/rust-api/migrations/20261210040400_futures_adl.sql`
- Modify: `apps/rust-api/crates/engines/risk/src/{lib,liquidation}.rs`,
  `apps/rust-api/crates/app/src/risk/{mod,cross,hedge}.rs`,
  `apps/rust-api/crates/app/src/adapters/futures_risk.rs`,
  `apps/rust-api/crates/modules/futures/src/app/{mod,projector,risk_loop,list_futures_positions,view}.rs`,
  `apps/rust-api/crates/modules/futures/src/domain/mod.rs`,
  `apps/rust-api/crates/modules/futures/src/http/schemas.rs`,
  `apps/rust-api/crates/modules/futures/src/infra/mod.rs`, `apps/specs/specs/oxbourse/futures.md`

## Steps

1. Engine `adl`: `adl_deficit`, `needs_adl`, `adl_score` / `adl_ranking`, `adl_quintile`,
   `adl_plan`; `ShortfallPolicy::Adl` replaces `PauseReduceOnly`.
2. Risk service: one mark set per tick (`cross::mark_set`, symbol → mark and tick sequence),
   verdicts from it; a `FullMarket` stage the fund cannot cover becomes an ADL (`risk::adl::decide`):
   `CancelAll` appended, the order never sent, the episode freed, `UseCases::apply_adl` called;
   every liquidation and ADL appended to `evt.risk_<symbol>.0` first (`RiskDecision`).
3. Module: `apply_adl` (one transaction, `futures_adl_applied`, reductions then the bankrupt side,
   balanced entries), `insurance_balance`; a shortfall alerts only (no pause, `pause_reduce_only`
   removed); `Risk::adl_quintiles` and `adlQuintile` on `listFuturesPositions`.
4. Migration `20261210040400_futures_adl.sql` (`futures_adl_applied`, no member column).
5. Spec RSK-52, RSK-54 and the rules ADL changes.

## Acceptance

- [x] A market-close stage whose deficit at mark exceeds the fund is replaced by an ADL of the
      opposite positions in profit, ranked by PnL % × effective leverage, at the bankruptcy price
      (RSK-52); one-way, hedge sides and cross positions alike.
- [x] ADL entries balance: reductions `trade` against `pnl:<SYMBOL>`, the bankrupt side a
      `liquidation` entry with no fee; applied once per decision id.
- [x] Every liquidation and ADL decision records the mark set its verdicts used (RSK-54).
- [x] `listFuturesPositions` gives `adlQuintile`.

## Gates

- [x] `pnpm gates:rust`; `pnpm lint:spec` 0 duplicates.

## Notes

- Files outside a strict ADL scope, touched because ADL replaces the pause: `projector.rs`,
  `risk_loop.rs` (`insurance_shortfall` alerts only), `infra/mod.rs` (`pause_reduce_only` gone).
- The migration was written by hand at the timestamp the brief fixed (20261210040400).
- For OXB-10.6 (tests): `crates/app/tests/futures_flows.rs`
  `a_fund_shortfall_pauses_the_market_to_reduce_only` asserts the v1 pause and now fails by
  design (RSK-22 v2: alert only); rewrite it to an ADL flow. Cases worth covering: ADL of a
  one-way long against one-way and hedge shorts, a cross bankrupt (wallet pays, then fund), a queue
  shorter than the size (episode continues), a decision replayed from its `evt.risk_` record.
- For OXB-10.5 (web, compat): native `adlQuintile` (0..5) is on `FuturesPosition`; the compat
  `adlQuantile` of positionRisk can map from it.
- ADL fills write no `futures_trades` row (no engine sequence to key it); the members see the
  position frames and the ledger entries (`reference` = the ADL id).

## Log

- 2026-12-09 in-progress → done (Dong Nguyen) in 14m: ADL replaces the reduce-only pause: a market-close stage the fund cannot cover reduces ranked opposite profitable positions (one-way, hedge, cross) at bankruptcy price via apply_adl; adlQuintile on listFuturesPositions; every liquidation/ADL decision recorded on evt.risk_<symbol>.0 with its mark set (RSK-54)
