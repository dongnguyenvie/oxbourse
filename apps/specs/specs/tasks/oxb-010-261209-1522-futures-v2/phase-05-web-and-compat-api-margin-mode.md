---
title: "OXB-10.5 Web and compat API: margin mode, position mode, brackets, ADL rank"
id: OXB-10.5
kind: phase
plan: OXB-10
status: done
area: web
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-10-5
blocked_by: [OXB-10.2, OXB-10.3, OXB-10.4]
specs: [XUI-5, XUI-22, XAP-30, XAP-36, RSK-51, RSK-52, RSK-53, FUT-14]
created: 2026-12-09
updated: "2026-12-10"
order: 5
started: "2026-12-09"
finished: "2026-12-10"
minutes: 62
---

# OXB-10.5 Web and compat API: margin mode, position mode, brackets, ADL rank

Plan: [OXB-10](./plan)

## Goal

Members switch modes and see ADL rank.

## Spec

XUI-5, XAP-30; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261210150000_futures_trade_sides.sql`,
  `apps/rust-api/crates/modules/futures/src/{app,http}/get_futures_margin_type.rs`,
  `apps/web/app/features/futures-trade/components/{futures-mode-controls,market-brackets}.vue`,
  `apps/web/app/features/futures-trade/composables/use-futures-modes.ts`,
  `apps/web/app/features/futures-positions/account-ratio.ts`
- Modify: `apps/rust-api/crates/modules/futures/src/` (`app/{adl,mod,place_futures_order,projector,triggers,view}.rs`,
  `domain/trigger.rs`, `http/{mod,schemas}.rs`, `http/compat/{error,stream,trade}.rs`,
  `infra/{mod,compat}.rs`), `apps/rust-api/crates/app/src/risk/{mod,hedge}.rs`,
  `apps/web/app/features/futures-trade/` (form, types, validation, place composable, barrel),
  `apps/web/app/features/futures-positions/` (table, margin dialog, actions),
  `apps/web/app/views/app/trade/futures/[symbol]/view.vue`, `apps/web/i18n/locales/{en,vi}.json`,
  spec `futures.md` (FUT-11, FUT-14, RSK-51, RSK-52, RSK-53), `trading-api.md` (XAP-36),
  `trading-web.md` (XUI-22)

## Steps

1. `pnpm gen rust:migration futures trade_sides`: position sides on `futures_trades`, ADL rows
   keyed by `adl_key`.
2. `pnpm gen rust:operation futures getFuturesMarginType get /futures/margin-type`.
3. Projector stores each side's position side; `apply_adl` records each reduction as a fill;
   `listFuturesMyTrades` / compat `userTrades` give `positionSide`.
4. Hedge mode conditional orders and attached TP/SL: gateway, per-side TP/SL group and expiry, a
   trigger book per side in the risk service.
5. Compat: `marginType` CROSSED, `positionRisk` `marginType` / `adlQuantile`, stream `mt` / `ps`.
6. Web: mode controls, hedge open / close in the form, brackets panel, positions tab (margin type,
   hedge side, ADL bars, account ratio), EN and VI text.

## Acceptance

- [x] Margin type and position mode can be read and switched on the futures screen; refusals show
      `MARGIN_TYPE_LOCKED` / `VALIDATION_FAILED` text (XUI-22).
- [x] Hedge mode orders carry `positionSide`; conditional orders and attached TP/SL are accepted in
      hedge mode (RSK-53).
- [x] Positions show margin type, hedge side, ADL quintile, and the cross account ratio (XUI-22).
- [x] Market tiers shown from `brackets` (RSK-50).
- [x] Compat: `marginType` CROSSED sets cross, `positionRisk` `adlQuantile`, `userTrades` real
      `positionSide`, `leverageBracket` from tiers (XAP-36).
- [x] ADL reductions write `futures_trades` rows and appear in my trades (RSK-52, FUT-14).

## Gates

- [x] `pnpm gates:web`
- [x] `pnpm gates:rust` (Rust touched)

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 1h 2m: Web: margin type / position mode controls (getFuturesMarginType new), hedge open/close with positionSide, risk tiers panel, positions margin type, hedge side, ADL quintile bars, cross account ratio (XUI-22). Compat: marginType CROSSED, positionRisk marginType/adlQuantile, userTrades real positionSide, stream mt/ps. Hedge conditional orders and attached TP/SL (per-side trigger books). ADL reductions write futures_trades rows (migration futures_trade_sides).
