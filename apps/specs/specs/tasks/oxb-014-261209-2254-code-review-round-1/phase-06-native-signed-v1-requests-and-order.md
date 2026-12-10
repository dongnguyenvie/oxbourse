---
title: OXB-14.6 Native signed /v1 requests and order rate limits
id: OXB-14.6
kind: phase
plan: OXB-14
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-14-6
blocked_by: [OXB-14.5]
specs: [XAP-4, XAP-7]
created: 2026-12-09
updated: "2026-12-09"
order: 6
started: "2026-12-09"
finished: "2026-12-09"
minutes: 12
---

# OXB-14.6 Native signed /v1 requests and order rate limits

Plan: [OXB-14](./plan)

## Goal

Native `/v1` order operations accept the XAP-7 signed headers and are rate-limited per member and per IP as XAP-4 says.

## Spec

XAP-4, XAP-7; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P1** `native_payload` (`apps/rust-api/crates/modules/apikeys_port/src/lib.rs:79`) has no caller; only the compat routes read `X-OXB-APIKEY` (`apps/rust-api/crates/modules/spot/src/http/compat/mod.rs:160`). OXB-7.7 is marked done but its note says "native bearer calls are not counted yet".
- **P1** `POST /v1/spot/orders`, cancel and cancel-all (`apps/rust-api/crates/modules/spot/src/http/place_spot_order.rs:68` etc.) take `MemberAuth` with no limiter; the only order limiter is `apps/rust-api/crates/modules/apikeys/src/app/verify.rs:136-144` (compat). One session floods the engine and the order log.

## Expected

A native-signed extractor next to `MemberAuth` for the order operations, and the XAP-4 order-class limiter (100 per 2 s per member and per IP) on place / cancel / cancel-all; or narrow XAP-7 in the spec in the same commit.

## Files owned

- Modify: `apps/rust-api/crates/modules/spot/src/http/{place_spot_order,cancel_spot_order,cancel_all_spot_orders}.rs`, `apps/rust-api/crates/modules/spot/src/http/mod.rs`, `apps/rust-api/crates/modules/apikeys/src/app/verify.rs`, `apps/rust-api/crates/modules/apikeys_port/src/lib.rs`, `apps/specs/specs/oxbourse/trading-api.md`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 12m: Native /v1 place, cancel and cancel-all accept XAP-7 native signed headers (OrderCaller/OrderJson) and count the XAP-4 order class per member and IP for bearer sessions; unit tests in spot http/native.rs.
