---
title: "OXB-15.16 Rate limits on every native order operation; compat rate classes"
id: OXB-15.16
kind: phase
plan: OXB-15
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-16
blocked_by: [OXB-15.1, OXB-15.13, OXB-15.35]
specs: [XAP-4]
created: 2026-12-10
updated: "2026-12-10"
order: 16
started: "2026-12-10"
finished: "2026-12-10"
minutes: 69
---

# OXB-15.16 Rate limits on every native order operation; compat rate classes

Plan: [OXB-15](./plan)

## Goal

Futures, binary and copy-desk order operations are counted in the order class like spot, and only place/cancel/cancel-all are.

## Spec

XAP-4; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/modules/futures/src/http/{place,cancel,cancel_all}_futures_order*.rs`, `apps/rust-api/crates/modules/binary/src/http/place_binary_order.rs`, `apps/rust-api/crates/modules/copytrading/src/http/{place,cancel,cancel_all}_my_lead_portfolio_order*.rs` take only `MemberAuth` and never call the limiter; spot counts a bearer session (`apps/rust-api/crates/modules/spot/src/http/native.rs:198`). One member can flood the futures shard queue and everyone else gets `ENGINE_BUSY`. XAP-4 (`apps/specs/specs/oxbourse/trading-api.md:19`) names only the three spot operations.
- **P2** `apps/rust-api/crates/modules/futures/src/http/compat/trade.rs:379` (`leverage`), `:409` (`marginType`), `:448` (`positionSide/dual` POST) are counted in `RateClass::Order` (50/s) though XAP-4 limits the order class to place, cancel and cancel-all.

## Expected

XAP-4 extended to every native order operation; a shared extractor counts bearer calls the way spot does; the three compat settings calls move to the other class.

## Files owned

- Modify: the http files named above, `apps/rust-api/crates/modules/futures/src/http/compat/trade.rs`, `apps/rust-api/crates/kernel/http/src/` (shared order-class extractor if moved out of spot), `apps/rust-api/crates/modules/spot/src/http/native.rs` (reuse only), `apps/specs/specs/oxbourse/trading-api.md` (XAP-4)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm format:check`

## Notes

## Log

- 2026-12-10 waiting for OXB-15.35 too
- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 1h 9m: Shared OrderMemberAuth extractor (kernel/http) counts bearer calls in the order class on the futures, binary and copy-desk order operations (closeMyLeadPortfolioPosition included, it places an order); compat leverage, marginType, positionSide/dual moved to the other class; XAP-4 extended. Test: crates/app/tests/order_rate_limit_http.rs.
