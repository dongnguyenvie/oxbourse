---
title: "OXB-15.23 Copytrading contract: camelCase admin operation ids, problem responses, wrapped answers"
id: OXB-15.23
kind: phase
plan: OXB-15
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-23
blocked_by: [OXB-15.6, OXB-15.7, OXB-15.16, OXB-15.19, OXB-15.12]
specs: [ENG-58, ENG-60, ENG-62, ENG-592, CPY-17]
created: 2026-12-10
updated: "2026-12-10"
order: 23
started: "2026-12-10"
finished: "2026-12-10"
minutes: 20
---

# OXB-15.23 Copytrading contract: camelCase admin operation ids, problem responses, wrapped answers

Plan: [OXB-15](./plan)

## Goal

Every copytrading operation has a camelCase id, lists its own problem responses, and wraps single answers; the web callers follow.

## Spec

ENG-58, ENG-60, ENG-62, ENG-592, CPY-17; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `operation_id = "AdminSetLeadPortfolioCaps"` (`apps/rust-api/crates/modules/copytrading/src/http/admin_set_lead_portfolio_caps.rs:36`), `AdminSetLeadPortfolioHidden` (`admin_set_lead_portfolio_hidden.rs:35`), `AdminSuspendLeadPortfolio` (`admin_suspend_lead_portfolio.rs:33`), `AdminRestoreLeadPortfolio` (`admin_restore_lead_portfolio.rs:33`); `openapi.yaml:6149,6183,6217,6251`. The Orval client is `AdminSet…` and the audit `operation` (`adminSetLeadPortfolioCaps`) no longer matches the contract.
- **P1** All 32 copytrading operations list only `default`: no 401 on bearer operations, no 403 `PERMISSION_REQUIRED` on the six staff ones, no 404 on `{id}` paths, no 422, none of the CPY-17 refusals (`COPY_OWN_PORTFOLIO`, `COPY_PORTFOLIO_FULL`, …), e.g. `admin_approve_lead_application.rs:41`.
- **P2** Single answers are bare (`CopyWalletView`, `LeadPortfolio`, `LeadPortfolioOrder`, `LeadTrader`, …) and `LeadPortfolioPositions` is `{data}` without `pageInfo` (ENG-60/61; spot now returns `SpotOrderResponse { order }`). The singular path `/v1/copy/lead-portfolio/me` breaks the plural-noun rule (ENG-58).

## Expected

camelCase `admin…` ids; the `oxb_kernel_http::openapi` problem sets plus each operation's own codes; wrapped single answers and `{data, pageInfo}` or a named list; web callers updated; spec CPY tables follow.

## Files owned

- Modify: `apps/rust-api/crates/modules/copytrading/src/http/**`, `apps/rust-api/crates/modules/copytrading/src/app/` (audit operation names only), `apps/web/app/features/copy-*/**` (callers of changed shapes), `apps/specs/specs/oxbourse/copy-trading.md`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm format:check`
- [x] `pnpm --filter web check-types`
- [x] `pnpm check:api:web`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 20m: CPY-77: camelCase admin ids, per-operation problem responses on all 32 operations, wrapped single answers, /v1/copy/lead-portfolios/me; web callers moved. Includes the merge of task/oxb-15-12 (guard.rs and lib.rs conflicts: both guards kept; order_rate_limit_http.rs no longer passes the removed FuturesAudit). Contract test copytrading_contract.rs; touched crates on a fresh Postgres: 266 passed, 0 failed, 2 ignored.
