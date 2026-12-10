---
title: "OXB-15.24 Futures contract: problem responses, wrapped answers, response names"
id: OXB-15.24
kind: phase
plan: OXB-15
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P2
owner:
branch:
blocked_by: [OXB-15.1, OXB-15.2, OXB-15.4, OXB-15.5, OXB-15.16, OXB-15.18, OXB-15.21]
specs: [ENG-58, ENG-60, ENG-61, ENG-592]
created: 2026-12-10
updated: "2026-12-10"
order: 24
---

# OXB-15.24 Futures contract: problem responses, wrapped answers, response names

Plan: [OXB-15](./plan)

## Goal

Futures operations list their own refusals and return wrapped single answers and paged lists; web callers follow.

## Spec

ENG-58, ENG-60, ENG-61, ENG-592; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P2** `placeFuturesOrder` lists no 409/503 (spot does); `getFuturesMarginType`, `setFuturesMarginType`, `getFuturesPositionMode`, `setFuturesPositionMode` list no problem responses at all (e.g. `apps/rust-api/crates/modules/futures/src/http/set_futures_position_mode.rs:30`).
- **P2** `FuturesOrder` (place/get/cancel), `FuturesPosition` (setLeverage, adjustMargin, setMarginType), `FuturesDepth` are bare; `ListFuturesMarketsResponse`, `ListFuturesPositionsResponse`, `ListFuturesFundingRatesResponse` (takes `first`, no `after`) are `{data}` without `pageInfo`; `FuturesPositionModeBody` is a leaked name.

## Expected

Each operation's codes listed; wrapped answers (`FuturesOrderResponse { order }` …); lists paged or named; web callers updated.

## Files owned

- Modify: `apps/rust-api/crates/modules/futures/src/http/**` (not `compat/`), `apps/web/app/features/futures-trade/**` and `apps/web/app/features/*admin*/**` (callers), `apps/specs/specs/oxbourse/futures.md`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
- [ ] `pnpm --filter web check-types`
- [ ] `pnpm check:api:web`

## Notes

