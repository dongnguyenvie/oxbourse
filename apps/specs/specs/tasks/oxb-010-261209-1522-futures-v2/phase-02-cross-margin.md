---
title: OXB-10.2 Cross margin
id: OXB-10.2
kind: phase
plan: OXB-10
status: done
area: rust
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-10-2
blocked_by: [OXB-10.1]
specs: [RSK-51]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 48
---

# OXB-10.2 Cross margin

Plan: [OXB-10](./plan)

## Goal

Account-level margin and liquidation order.

## Spec

RSK-51; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/migrations/20261210020200_futures_margin_types.sql`;
  `apps/rust-api/crates/engines/risk/src/cross.rs`;
  `apps/rust-api/crates/modules/futures/src/{domain/cross.rs,infra/margin_type.rs,app/cross_margin.rs,app/set_futures_margin_type.rs,http/set_futures_margin_type.rs}`;
  `apps/rust-api/crates/app/src/risk/cross.rs`
- Modify: `apps/specs/specs/oxbourse/futures.md` (FUT-2, FUT-11, FUT-13, FUT-14, FUT-16, RSK-34,
  RSK-51); `apps/rust-api/crates/engines/risk/src/{lib.rs,liquidation.rs}`;
  `apps/rust-api/crates/modules/futures/src/{domain/mod.rs,domain/risk_loop.rs,infra/mod.rs,app/mod.rs,app/projector.rs,app/risk_loop.rs,app/view.rs,app/adjust_futures_margin.rs,app/set_futures_leverage.rs,app/list_futures_positions.rs,http/mod.rs,http/schemas.rs}`;
  `apps/rust-api/crates/app/src/{adapters/futures_risk.rs,risk/mod.rs}`;
  `apps/rust-api/crates/kernel/core/src/codes.rs`, `packages/core/src/constants/error-code.constant.ts`
  (two codes); `apps/rust-api/crates/modules/users/src/domain/registry.rs` (the new table)

## Steps

1. `pnpm gen rust:operation futures setFuturesMarginType post /futures/margin-type`; the migration
   `futures_margin_types` (member, symbol, `isolated` | `cross`; no row = isolated), its registry
   entry.
2. Engine `cross.rs`: `CrossLeg`, `CrossAccount` (account ratio, worst leg, `CrossVerdict` with the
   backing of the rest of the account), `settle_cross_liquidation_fill` (wallet before the fund);
   `LiqAccount::Wallet`; `Liquidator::on_mark_with` taking the cross verdicts (`on_mark` delegates
   with none).
3. Module: `MarginType`, `wallet_cover` (member fills, FUT-13), `cross_funding_effect` (RSK-34),
   `LiquidationFill.wallet`; projector and funding post the wallet's part from `available`;
   `setFuturesMarginType` (`MARGIN_TYPE_LOCKED`), `adjustFuturesMargin` refuses cross
   (`MARGIN_TYPE_CROSS`); `FuturesPosition.marginType`; `cross_accounts` for the risk service.
4. Risk service: per mark tick, the cross accounts of the symbol's cross holders weighed with the
   newest marks of the other symbols, verdicts into `on_mark_with`.
5. Spec: RSK-51 written out; FUT-2, FUT-11, FUT-13, FUT-14, FUT-16, RSK-34.

## Acceptance

- [x] A member sets a symbol cross with no position and no open order there (RSK-51).
- [x] Cross positions share the wallet: a loss or fee past the position margin is paid from
      `available` before the insurance fund, in member fills, liquidation fills and funding.
- [x] The account ratio decides liquidation; its worst position is closed first, tick by tick,
      until the account is safe; RSK-22 still pauses the symbol on a fund shortfall.

## Gates

- [x] `pnpm gates:rust`.

## Notes

- Shared type changes (for the integrator, 10.3 runs in parallel): engine `LiqAccount` gains
  `Wallet`; `Liquidator::on_mark_with(…, cross: &BTreeMap<MemberId, CrossVerdict>, …)` is new and
  `on_mark` delegates to it; module `LiqAccount` gains `Wallet`, `LiquidationFill` gains
  `wallet: Option<i128>`; `FuturesPosition` gains `margin_type` (set by `with_margin_type`, which
  also clears a cross position's liquidation price); the projector's `post` takes a
  `WalletCover`. Margin type lives in its own table, so `futures_positions` is unchanged; with
  hedge mode one type covers both sides of a symbol.
- Merged OXB-10.3 (hedge mode) on this branch and reconciled: a cross account holds its
  positions by (symbol, side), each side of a symbol a leg of its own; the risk service gives one
  verdict per side (`CrossVerdicts { both, long, short }`) and the hedge liquidators take theirs
  through `on_mark_with`; `setFuturesMarginType` locks the open rows of every side
  (`lock_open_positions`); member fills, liquidation fills and funding on a hedge side post the
  wallet's part as on a one-way position.
- Account equity counts `available` and the cross positions only (order holds and isolated
  margins do not), so every amount it counts is one settlement can reach.
- The other symbols' marks are the newest tick the risk service has run for each (in memory): a
  restart weighs a symbol's position at its entry value until its first tick. Replay is exact per
  symbol; across symbols it depends on the order the followers ran.
- `positionRisk` / `marginType` on the compat API (still refusing `CROSSED`) and the web margin
  mode toggle and i18n for `MARGIN_TYPE_LOCKED` / `MARGIN_TYPE_CROSS` are OXB-10.5; the account
  ratio is not shown yet (10.5 can add it). `adminFuturesPositions` and the data export show
  positions as isolated.
- For OXB-10.6: tables on `CrossAccount` (ratio, worst leg, backing), `settle_cross_liquidation_fill`
  (wallet before fund, remainder back to the wallet, conservation), `wallet_cover`,
  `cross_funding_effect`, and a flow where one cross loss drains `available` before the fund.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 48m: cross margin per member and symbol: setFuturesMarginType, account ratio over the wallet's available and the cross positions, worst-first liquidation backed by the account, wallet pays before the fund in member fills, liquidation fills and funding; reconciled with hedge mode (10.3 merged)
