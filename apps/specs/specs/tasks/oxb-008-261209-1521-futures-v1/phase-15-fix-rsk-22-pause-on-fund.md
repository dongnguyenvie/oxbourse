---
title: "OXB-8.15 Fix: RSK-22 pause on fund shortfalls outside liquidation"
id: OXB-8.15
kind: phase
plan: OXB-8
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-15
blocked_by: []
fixes: OXB-8.12
specs: [FUT-1, RSK-1, RSK-20, RSK-30]
created: 2026-12-09
updated: "2026-12-09"
order: 15
started: "2026-12-09"
finished: "2026-12-09"
minutes: 0
---

# OXB-8.15 Fix: RSK-22 pause on fund shortfalls outside liquidation

Plan: [OXB-8](./plan) · found by [OXB-8.12](./phase-12-test-pnl-margin-liquidation-funding-tables)

## Bug

- Failing test: apps/rust-api/crates/app/tests/futures_flows.rs › a_member_loss_beyond_margin_covered_by_an_empty_fund_pauses_the_market
- Expected: market status reduce_only and an alert=insurance_shortfall log once the fund goes below zero
- Actual: A member order's fill whose realized loss (or fee) exceeds the position margin is covered by insurance:<ASSET> in the FUT-13 projector (loss_cover / fee_cover) even when the fund goes below zero, and the market is not paused and no alert is logged; only liquidation fills apply RSK-22. Decide in the spec (RSK-22, RSK-26, FUT-13) whether any fund shortfall pauses the symbol, then apply it in settle_side (and funding payer covers, RSK-31) or narrow RSK-22's wording.: fund at -500 USDT, market status trading, no alert

## Files owned

- Modify: `apps/rust-api/crates/modules/futures/src/app/projector.rs`, `.../app/risk_loop.rs`, `.../domain/position.rs`, `.../domain/mod.rs`, `apps/specs/specs/oxbourse/futures.md` (RSK-22, FUT-13)

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-8.12.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] `pnpm gates:rust`, `pnpm lint:spec` 0 duplicates, `pnpm format:check`
- [x] futures_flows 8/8 and oxb_engine_risk on Postgres (Docker)

## Notes

- The fund still goes below zero by the cover (RSK-26, the test expects it); the shortfall is the cover less what the fund held. Funding shortfalls (RSK-31) pause too. The alert logs on every shortfall, the status changes only from `trading`. Merged origin/task/oxb-8-14 (8.14, 8.16) and the flows harness reads `pnl_account`.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 0m: A member fill's loss or fee cover and a funding payment the fund does not hold now pause the symbol to reduce-only and log alert=insurance_shortfall in the same transaction (one shared helper with liquidation); RSK-22 and FUT-13 specced; futures_flows target test passes
