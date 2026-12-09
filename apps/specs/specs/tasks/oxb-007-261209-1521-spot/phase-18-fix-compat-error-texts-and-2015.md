---
title: "OXB-7.18 Fix: Compat error texts and -2015 status for ccxt clients"
id: OXB-7.18
kind: phase
plan: OXB-7
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-7-17
blocked_by: []
fixes: OXB-7.14
specs: [SPT-1, SPT-4, EXC-22, XAP-30]
created: 2026-12-09
updated: "2026-12-09"
order: 18
started: "2026-12-09"
finished: "2026-12-09"
minutes: 5
---

# OXB-7.18 Fix: Compat error texts and -2015 status for ccxt clients

Plan: [OXB-7](./plan) · found by [OXB-7.14](./phase-14-test-book-property-tests-replay-determinism)

## Bug

- Failing test: packages/compat-contract/tests/compat-contract.test.mjs › filter failures, a lack of funds and a missing scope reach a ccxt client with their class (XAP-33)
- Expected: ccxt raises InvalidOrder (-1013 tick), InsufficientFunds (-2010) and PermissionDenied (-2015 scope)
- Actual: A ccxt client of the /api/v3 layout (XAP-32) gets the wrong error class for three compat errors (XAP-33): it classifies -1013 and -2010 by the layout's message texts ('Filter failure: PRICE_FILTER' etc., 'Account has insufficient balance for requested action.'), so 'price is not a multiple of the tick size' arrives as BadRequest and 'insufficient funds' as InvalidOrder instead of InvalidOrder and InsufficientFunds; and a missing TRADE scope answers -2015 with HTTP 403, which the layout uses for its firewall, so ccxt raises DDoSProtection (back off) instead of PermissionDenied. Write the layout's message texts for these codes into XAP-33 and answer -2015 with 401.: BadRequest {code:-1013,msg:'price is not a multiple of the tick size'}; InvalidOrder {code:-2010,msg:'insufficient funds'}; DDoSProtection on HTTP 403 {code:-2015}

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-7.14.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-7.14 reruns the tests -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 5m: compat texts and -2015 as 401 (XAP-33). Notes for 7.14: contract cases at lines 384 and 413 match /"code":-2010/ and /"code":-2015/ in the error text, but ccxt throws these by exact message only, so they cannot hold with the XAP-33 texts; the later case (418) covers the classes.
