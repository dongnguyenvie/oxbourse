---
title: "OXB-15.35 Fix: spot: bearer order path skips the consent check"
id: OXB-15.35
kind: phase
plan: OXB-15
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-35
blocked_by: []
fixes: OXB-15.16
specs: [ACC-27, ACC-92, XAP-4, MKD-26]
created: 2026-12-10
updated: "2026-12-10"
order: 35
started: "2026-12-10"
finished: "2026-12-10"
minutes: 1
---

# OXB-15.35 Fix: spot: bearer order path skips the consent check

Plan: [OXB-15](./plan) · found by [OXB-15.16](./phase-16-rate-limits-on-every-native-order)

## Bug

- Failing test: `apps/rust-api/crates/app/tests/spot_http.rs`, `spot_orders_need_the_current_consent`
- Expected: a bearer member who has not accepted the current Terms and Privacy gets 403
  `CONSENT_REQUIRED` from `placeSpotOrder`, `cancelSpotOrder` and `cancelAllSpotOrders` (ACC-27,
  ACC-92).
- Actual: the spot caller extractor ran only the member guard, so the order went on to validation
  and the engine. `GET /v1/realtime` had the same gap: such a member opened a socket with their
  private events.

## Files owned

- Modify: `apps/rust-api/crates/modules/spot/src/http/native.rs`,
  `apps/rust-api/crates/modules/realtime/src/http/realtime.rs`,
  `apps/rust-api/crates/modules/realtime/src/app/session_check.rs`, `accounts.md` (ACC-92)

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-15.16.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [x] `pnpm gates:rust`, `pnpm check:api:web`, `pnpm lint:spec`
- [x] `cargo test -p oxb_mod_spot -p oxb_mod_realtime -p oxb_app` with `TEST_DATABASE_URL`

## Notes

- Every other module takes `MemberAuth`; `MemberAuthSkipConsent` is used by the ACC-27 operations
  only. `submitSupportRequest` reads the bearer header optionally and stays as is: the form is open
  to anonymous callers, so the member id adds no access.
- Not changed: requests authenticated by an API key (native signed and compat, XAP-7, XAP-35) are
  not checked for consent by any module. Whether a member's keys stop until they accept a new
  version is a product decision.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 1m
