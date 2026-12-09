---
title: OXB-9.12 Lead portfolio trading and funding
id: OXB-9.12
kind: phase
plan: OXB-9
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-9-12
blocked_by: [OXB-9.3]
specs: [CPY-70, CPY-71, CPY-72, CPY-73, CPY-74, CPY-75]
created: 2026-12-09
updated: "2026-12-09"
order: 12
started: "2026-12-09"
finished: "2026-12-09"
minutes: 2
---

# OXB-9.12 Lead portfolio trading and funding

Plan: [OXB-9](./plan)

## Goal

The approved lead funds the portfolio's futures account (keyed by the portfolio id) and trades it
through the futures order path, so its fills drive the mirroring engine; the slippage cap of
mirrored orders is config with a per-portfolio override.

## Spec

CPY-70 (funding, transfers), CPY-71 (withdrawal limit), CPY-72 (trading operations), CPY-73
(reads), CPY-74 (`COPY_MAX_SLIPPAGE_BPS` config and `maxSlippageBps`), CPY-75 (404, suspended
portfolio reduces only); CPY-21 and CPY-27 cite CPY-74. Written into `copy-trading.md` in the same
commit (ENG-531).

## Files owned

- Create: `apps/rust-api/migrations/20261210011200_copytrading_lead_portfolio_trading.sql`,
  copytrading `app/lead_desk.rs`, `domain/lead_desk.rs`, `infra/lead_transfers.rs`,
  `http/lead_desk_schemas.rs`, and per operation `app/<op>.rs` + `http/<op>.rs` for
  `transferMyLeadPortfolioFunds`, `listMyLeadPortfolioTransfers`, `getMyLeadPortfolioBalance`,
  `placeMyLeadPortfolioOrder`, `cancelMyLeadPortfolioOrder`, `cancelAllMyLeadPortfolioOrders`,
  `closeMyLeadPortfolioPosition`, `setMyLeadPortfolioLeverage`, `listMyLeadPortfolioPositions`,
  `listMyLeadPortfolioOpenOrders`, `listMyLeadPortfolioOrderHistory`;
  `apps/rust-api/crates/app/src/adapters/copytrading_desk.rs`.
- Modify: copytrading `lib.rs` (`CopytradingModule::new` takes the desk), `app/mod.rs`,
  `app/mirror.rs`, `app/update_my_lead_portfolio.rs`, `domain/mod.rs`, `domain/mirror.rs`,
  `infra/mod.rs`, `infra/mirrors.rs`, `http/mod.rs`, `http/schemas.rs`,
  `http/update_my_lead_portfolio.rs`; `crates/app/src/adapters/{mod,copytrading_mirror}.rs`,
  `crates/app/src/modules/copytrading.rs`; `kernel/config` (`COPY_MAX_SLIPPAGE_BPS`),
  `kernel/core/src/codes.rs` (`COPY_WITHDRAW_LIMIT`), `apps/rust-api/.env.example`,
  `users/src/domain/registry.rs` (`copy_lead_transfers`); `copy-trading.md`.

## Steps

1. `pnpm gen rust:migration copytrading lead_portfolio_trading` (renamed to `20261210011200`):
   `copy_lead_portfolios.max_slippage_bps`, `copy_mirrors.slippage_bps`, `copy_lead_transfers`.
2. `pnpm gen rust:operation copytrading <op> ...` for the eleven operations (tag `copytrading`,
   paths under `/copy/lead-portfolio/me/`), then the use cases on the `LeadDesk` port the module
   declares (ENG-583) and the HTTP bodies (`LeadPortfolioOrder`, `LeadPortfolioPosition`,
   `LeadPortfolioTransfer`, `LeadPortfolioBalance`).
3. Domain: `withdrawable` (free collateral less unrealized loss, equity kept at `LEAD_MIN_BALANCE`
   while copy wallets are open).
4. `COPY_MAX_SLIPPAGE_BPS` in the engine config group (default 50, 1..1000); the fan-out snapshots
   the portfolio's cap on each copy; `updateMyLeadPortfolio` takes `maxSlippageBps` (0 = default).
5. `oxb_app`: `CopytradingDesk` over the futures use cases and the ledger (transfers between the
   lead's and the portfolio's futures `available`).

## Acceptance

- [x] Transfers in and out are one balanced ledger entry keyed `copy-lead:<portfolioId>:<key>`,
      idempotent per key, `INSUFFICIENT_FUNDS` on a short source (CPY-70).
- [x] A transfer out never exceeds free collateral less unrealized loss, nor takes equity below
      `LEAD_MIN_BALANCE` while copiers are open: 422 `COPY_WITHDRAW_LIMIT` (CPY-71).
- [x] Place, cancel, cancel all, close and leverage on the portfolio account go through the futures
      use cases with their checks; fills feed the mirroring engine (CPY-72).
- [x] Balance, positions, open orders, order history and transfers readable by the lead (CPY-73).
- [x] Slippage cap from config with per-portfolio override, snapshotted per copy (CPY-74).
- [x] Suspended portfolio reduces only (CPY-75).

## Gates

- [x] `pnpm gates:rust`; `pnpm lint:spec` 0 duplicates; `check:schema-names`.

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 2m: Lead desk ops on the portfolio futures account; COPY_MAX_SLIPPAGE_BPS config with per-portfolio maxSlippageBps
