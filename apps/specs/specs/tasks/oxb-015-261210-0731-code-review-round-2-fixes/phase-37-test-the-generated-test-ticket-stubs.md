---
title: "OXB-15.37 Test: the generated test-ticket stubs left after OXB-15.32"
id: OXB-15.37
kind: phase
plan: OXB-15
status: done
area: test
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-37
blocked_by: [OXB-15.32]
specs: [ENG-441, ENG-442, ENG-444]
created: 2026-12-10
updated: "2026-12-10"
order: 37
started: "2026-12-10"
finished: "2026-12-10"
minutes: 48
---

# OXB-15.37 Test: the generated test-ticket stubs left after OXB-15.32

Plan: [OXB-15](./plan)

## Goal

Every generated `#[ignore = "test ticket: OXB-15.37: …"]` stub is a written test, or is deleted with
a pointer to the suite that covers it; `cargo test --workspace` on a freshly migrated
`TEST_DATABASE_URL` reports no ignored stub.

## Spec

ENG-441, ENG-442 (a use case that calls its own `infra` functions is tested in the module's
database suite, its pure steps in `domain/`), ENG-444 (an HTTP test mounts the real router).

## Findings

OXB-15.32 wrote or deleted 86 of the 149 stubs (the router suite `crates/app/tests/operations_http.rs`,
the domain unit tests of wallet, spot, apikeys and `oxb_kernel_core::signing`) and tagged the other
63 with this phase's id (`grep -rn 'test ticket: OXB-15.37' apps/rust-api/crates`):

- **P2** wallet (23): the use cases `createWithdrawal`, `adminApproveWithdrawal` (four eyes),
  `adminRejectWithdrawal`, `failWithdrawal`, `depositAddress`, `addWithdrawAddress` (step-up, cap,
  24 h delay), `removeWithdrawAddress`, `setWithdrawWhitelist`, the lists, the sweep and send jobs,
  the three `publish_*` outbox writes, and their HTTP handlers (`createWithdrawal`,
  `depositAddress`, `addWithdrawAddress`, `removeWithdrawAddress`, approve, reject); the router stub.
- **P2** futures (15): `cancelAllFuturesOrders`, `listFuturesFundingRates` (RSK-32 answer), the
  domain `market.rs` / `order.rs` filters, the HTTP of place, cancel, cancel-all and
  `adjustFuturesMargin` past their refusals (they need an engine shard), the compat surface
  (`compat/{mod,params,public,shape,stream,trade}.rs`, XAP-30, XAP-31); the router stub.
- **P2** spot (10): `cancelSpotOrder`, `cancelAllSpotOrders`, `listSpotMyTrades`, the kill switch
  audit (`admin_mm_bot.rs`, XAD-22), the domain `order.rs`, the compat params, shapes and signed
  endpoints; the router stub.
- **P2** faucet (8): `createFaucetTopup` and `adminGrantFaucet` (use case and HTTP; a grant stops
  every withdrawal of its database, FCT-12, so on an isolated database), `faucetStatus` with the
  flag on, `adminGetFaucetStats` totals, `adminSetFaucetPaused` audit; the router stub.
- **P3** marketdata (3, candles), paper (2, the market-maker cycle and ladder, PAP-10, PAP-11),
  apikeys (2: `verify.rs` XAP-7 order of checks, the router stub).

## Files owned

- Modify: the files that carry a `test ticket: OXB-15.37` stub under `apps/rust-api/crates/`
- Create: test files under `apps/rust-api/crates/app/tests/` and module `tests/`

## Steps

1. Per stub: write the test where it stands (pure rules) or in the module's or `crates/app` database
   suite (use cases on `infra`, HTTP through the router, ENG-444), then delete the stub, leaving a
   pointer comment when the test lives elsewhere.
2. A suite that changes shared state (faucet pause or grants, the market maker, markets) runs on an
   `isolated_db` as `operations_http.rs` does.

## Acceptance

- [ ] `grep -rn 'test ticket' apps/rust-api/crates` finds nothing.

## Gates

- [ ] `TEST_DATABASE_URL=… cargo test --workspace`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 48m: All 63 test-ticket stubs replaced by tests or a pointer to the covering suite. New suites in crates/app/tests: engine_ops_http (real matching shards), wallet_ops_flows, faucet_ops_http, apikeys_verify, candles_http, module_router_tags. cargo test --workspace on a freshly migrated database: 1122 passed, 0 failed, 18 ignored (NATS, live network, load, doctests). No product code behaviour changed. The futures compat surface is covered through the router; the ccxt contract suite (XAP-32) still covers spot only.
