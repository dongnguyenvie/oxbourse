---
title: OXB-14.27 Matching engine refuses a zero price
id: OXB-14.27
kind: phase
plan: OXB-14
status: done
area: rust
model: haiku
brainstorm: no
priority: P3
owner: Dong Nguyen
branch: task/oxb-14-27
blocked_by: [OXB-14.1, OXB-14.14]
specs: [SPT-2, EXC-22]
created: 2026-12-09
updated: "2026-12-10"
order: 27
started: "2026-12-10"
finished: "2026-12-10"
minutes: 0
---

# OXB-14.27 Matching engine refuses a zero price

Plan: [OXB-14](./plan)

## Goal

The engine rejects a limit order at 0 ticks instead of relying on the gateway.

## Spec

SPT-2, EXC-22; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 1 review ([review](./review)), each checked in the code:

- **P3** `apps/rust-api/crates/engines/matching/src/matcher.rs:248-249` divides by `quote_per_lot(maker.price)`; `check_limit` does not reject `price == 0`, so a resting 0-tick order plus a `MarketQuote` taker panics the book thread. Today the API's `Market::ticks` requires ≥ 1 tick, so this is defence in depth (not reached through the API).

## Expected

`check_limit` rejects a zero price with a reject reason written into SPT-2.

## Files owned

- Modify: `apps/rust-api/crates/engines/matching/src/{matcher,spec}.rs`, `apps/specs/specs/oxbourse/spot.md`

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`
## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 0m: Matching engine refuses a limit order at zero ticks (ZeroPrice, SPT-2, SPT-12 zero_price); unit test added; gates:rust and lint:spec pass.
