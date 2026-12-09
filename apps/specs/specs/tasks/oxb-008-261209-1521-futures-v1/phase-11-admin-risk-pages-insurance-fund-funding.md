---
title: "OXB-8.11 Admin: risk pages, insurance fund, funding history"
id: OXB-8.11
kind: phase
plan: OXB-8
status: done
area: web
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-11
blocked_by: [OXB-8.7]
specs: [XAD-32]
created: 2026-12-09
updated: "2026-12-09"
order: 11
started: "2026-12-09"
finished: "2026-12-09"
minutes: 9
---

# OXB-8.11 Admin: risk pages, insurance fund, funding history

Plan: [OXB-8](./plan)

## Goal

Staff watch risk.

## Spec

XAD-32; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/modules/futures/src/{app,http}/admin_futures_{positions,liquidations,insurance_fund,insurance_flows,funding_rates}.rs`,
  `.../futures/src/app/audit.rs`, `apps/rust-api/crates/app/src/adapters/futures_risk_book.rs`,
  `apps/web/app/features/admin-futures-risk/**`, `apps/web/app/views/admin/futures-risk/**`,
  `apps/web/app/pages/admin/futures-risk.vue`
- Modify: the futures module wiring (`app/mod.rs`, `http/mod.rs`, `http/schemas.rs`,
  `http/list_futures_funding_rates.rs`, `infra/mod.rs`, `lib.rs`, `Cargo.toml`), `oxb_app`
  (`adapters/mod.rs`, `modules/futures.rs`), `PermissionKey` `ExchangeRiskRead` (kernel `enums.rs`,
  `admin_port`, `packages/core` permission enum and `rbac.constant.ts`), web nav (`routes.ts`,
  `nav-icons.ts`, `nuxt.config.ts`, `orval.config.ts`, EN and VI locales),
  `apps/specs/specs/oxbourse/trading-admin.md` (XAD-1, XAD-32)

## Steps

1. `pnpm gen rust:operation futures` for the five `admin-futures` operations, then hand edits: staff
   permission check and audit (`exchange:risk_read`), `Audit` and `Book` ports (the ledger's
   `insurance:<ASSET>` read in `oxb_app`), positions ranked by margin ratio.
2. `pnpm gen web:admin-page futures-risk`; feature composables over the generated `admin-futures` and
   `futures` services; five tabs (positions, liquidations, funding, insurance fund, risk parameters).
3. Spec XAD-1 (key `exchange:risk_read`) and XAD-32 (operations and page).

## Acceptance

- [x] Staff see open positions by margin ratio, liquidation entries, funding history per symbol, the
  insurance fund balance with its flows and the paused symbols, and per-symbol risk parameters (XAD-32).
- [x] Every operation is tag `admin-futures` under `/v1/admin`, behind `exchange:risk_read`, refusals audited.
- [x] Ledger and fund amounts are integer minor units as digits; UI text in EN and VI.

## Gates

- [x] `pnpm gates:web` (and `check:enums`, `check:schema-names`, `check:user-data`, `check:migrations`,
  `lint:spec`, `check:docs`, `check:generated`, clippy of the touched crates); plan branch merged and
  gates run again.

## Notes

- Risk parameters are read-only: they come from `listFuturesMarkets`; editing them (and a manual
  pause / resume of a perp symbol) is not in this phase and needs a `markets_write`-style futures
  operation.
- The fund reads (`FuturesBook` in `oxb_app`) query the ledger tables directly (one account lookup, one
  entries query); a `ledger_port` method would be cleaner when the ledger gets a system-account read.
  The fund is the settle asset of the first perp market (v1 settles in USDT only, FUT-1).
- Positions are ranked in memory over at most 5 000 open positions per request (offset cursor); a
  risk-service table of ratios would replace that at scale.
- Not covered by this phase: the risk loop (OXB-8.13) writes the liquidation and fund entries these pages
  read; until it runs the pages are empty. Needs `pnpm --filter rust-api openapi` + `pnpm generate`
  after a pull (generated code is gitignored).
- `oxb_mod_admin_port::tests::rbac_table_matches_core` already failed before this phase (its CORE list
  lacks the ledger keys); left for the test ticket OXB-8.12.
- `apps/web/orval.config.ts` gains tags `futures` and `admin-futures`; OXB-8.9 / 8.10 add the same
  `futures` line, a merge keeps one.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 9m: admin-futures operations (positions by margin ratio, liquidations, insurance fund and flows, funding history) behind exchange:risk_read, /admin/futures-risk console with 5 tabs EN+VI, XAD-1/XAD-32
