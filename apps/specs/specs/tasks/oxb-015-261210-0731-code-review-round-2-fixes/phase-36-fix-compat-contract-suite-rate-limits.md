---
title: "OXB-15.36 Fix: compat: contract suite rate limits and stale-consent user data socket"
id: OXB-15.36
kind: phase
plan: OXB-15
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-36
blocked_by: []
fixes: OXB-15.35
specs: [XAP-4, XAP-32, XAP-33, XAP-35, XAP-37, ACC-27, ACC-92]
created: 2026-12-10
updated: "2026-12-10"
order: 36
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-15.36 Fix: compat: contract suite rate limits and stale-consent user data socket

Plan: [OXB-15](./plan) · found by [OXB-15.35](./phase-35-fix-spot-bearer-order-path-skips)

## Bug

- Failing test: `pnpm --filter @repo/compat-contract test:contract`;
  `apps/rust-api/crates/app/tests/spot_http.rs`, `compat_sockets_close_when_the_consent_goes_stale`
- Expected: the contract suite passes (XAP-32) with production limits unchanged (XAP-4); a user
  data socket closes once its member's consent goes stale (ACC-27, XAP-33).
- Actual: the suite got 429 `RATE_LIMITED`, the limits being constants; an open socket kept
  streaming until its listen key expired.

## Files owned

- Modify: `kernel/config` (`API_RATE_ORDER_LIMIT`, `API_RATE_OTHER_LIMIT`), `.env.example`,
  `modules/apikeys`, `modules/spot/src/http/compat/stream.rs`,
  `modules/futures/src/http/compat/stream.rs`, `app/examples/compat_contract_server.rs`,
  `trading-api.md`, `accounts.md`

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-15.35.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] `pnpm gates:rust`, `pnpm check:api:web`, `pnpm lint:spec`
- [x] `test:contract` 12/12
- [x] `cargo test` of config, apikeys, spot, futures and `oxb_app` with `TEST_DATABASE_URL`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m
