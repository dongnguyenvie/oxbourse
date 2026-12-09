---
title: OXB-10.1 Risk-limit tiers and leverage brackets
id: OXB-10.1
kind: phase
plan: OXB-10
status: done
area: rust
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-10-1
blocked_by: [OXB-8.12]
specs: [RSK-50]
created: 2026-12-09
updated: "2026-12-09"
order: 1
started: "2026-12-09"
finished: "2026-12-09"
minutes: 15
---

# OXB-10.1 Risk-limit tiers and leverage brackets

Plan: [OXB-10](./plan)

## Goal

Tiers gate leverage and MMR.

## Spec

RSK-50; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/migrations/20261210000100_futures_market_brackets.sql`
- Modify: `apps/specs/specs/oxbourse/futures.md` (FUT-11, RSK-6, RSK-7, RSK-50);
  `apps/rust-api/crates/modules/futures/src/{domain/market.rs,domain/mod.rs,domain/position.rs,infra/mod.rs,app/gateway.rs,app/view.rs,app/mod.rs,http/schemas.rs,http/compat/trade.rs,http/compat/public.rs}`;
  `apps/rust-api/crates/app/src/adapters/futures_risk.rs`

## Steps

1. `pnpm gen rust:migration futures market_brackets` (renamed to a plan-unique timestamp):
   `futures_market_brackets` (symbol, bracket, cap in minor units, max leverage, MMR bps), the
   seeded tier tables, any other market's v1 bracket copied in, `max_leverage` / `mmr_bps` dropped
   from `futures_markets`.
2. Domain `MarketBracket`, `Tier`; `Market.brackets` with `max_leverage()`, `mmr_bps()`,
   `tiers()`, `max_notional()`; `RiskSpec.brackets` (no longer `Copy`).
3. The market query reads the brackets as one JSON column; the risk adapter builds `MarginTiers`
   from them (RSK-6 checked there).
4. `listFuturesMarkets` gains `brackets`; compat `leverageBracket` gives the whole table,
   `maxNotionalValue` follows the member's leverage.
5. Spec: RSK-50 written out, RSK-7 refusal code, RSK-6 and FUT-11 wording.

## Acceptance

- [x] A market's tiers are stored per bracket and drive MMR, liquidation price, `setLeverage` and
      order admission (RSK-50, through `MarginTiers`).
- [x] The tables are readable natively and on the compat API.

## Gates

- [x] `pnpm gates:rust`; also `check:migrations`, `check:schema-names`, `lint:spec` (0 duplicates).

## Notes

- The engine already handled several brackets (`MarginTiers::new`); no engine change.
- An order that leaves the position in a bracket below the member's leverage answers
  `LEVERAGE_TOO_HIGH` (what the engine always did); RSK-7 said `INSUFFICIENT_MARGIN`, now fixed.
- No admin operation edits the tiers yet (SQL only); a later ticket can add one.
- A market without bracket rows (as the integration tests insert) has the default 20× / 0.5 %.
- For OXB-10.5: `FuturesMarket.brackets` is new in the contract; the web can show it.
- For OXB-10.6: worth tables on bracket-edge MMR, order rejection crossing a tier, and
  `max_notional`.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 15m: futures_market_brackets table with seeded BTC/ETH tier tables; brackets drive MMR, liquidation, setLeverage and order admission; listFuturesMarkets brackets; compat leverageBracket and maxNotionalValue; RSK-50/RSK-7 spec
