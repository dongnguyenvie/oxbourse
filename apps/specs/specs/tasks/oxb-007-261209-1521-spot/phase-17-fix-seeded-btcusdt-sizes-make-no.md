---
title: "OXB-7.17 Fix: Seeded BTCUSDT sizes make no whole engine units"
id: OXB-7.17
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
order: 17
started: "2026-12-09"
finished: "2026-12-09"
minutes: 5
---

# OXB-7.17 Fix: Seeded BTCUSDT sizes make no whole engine units

Plan: [OXB-7](./plan) · found by [OXB-7.14](./phase-14-test-book-property-tests-replay-determinism)

## Bug

- Failing test: packages/compat-contract/tests/compat-contract.test.mjs › the development markets take orders: BTCUSDT
- Expected: an order on the seeded BTCUSDT is accepted
- Actual: The development seed creates BTCUSDT with tick 0.01 and step 0.00001 over USDT scale 6, so one lot at one tick is 0.1 quote minor units (not whole, SPT-10); every order on BTCUSDT (native or compat) answers 500 INTERNAL / -1000 'the market's tick and step sizes do not make whole minor units'. The seed must write sizes that make whole engine units (or go through the adminCreateSpotMarket check, XAD-21 422).: 500 {code:-1000} INTERNAL: BTCUSDT: the market's tick and step sizes do not make whole minor units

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
- 2026-12-09 in-progress → done (Dong Nguyen) in 5m: BTCUSDT seed step 0.0001 (tick x step = 1 USDT minor unit); adminCreateSpotMarket already 422s non-whole sizes (XAD-21)
