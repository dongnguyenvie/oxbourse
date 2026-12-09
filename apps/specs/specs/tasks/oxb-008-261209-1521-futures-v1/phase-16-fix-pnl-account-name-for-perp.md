---
title: "OXB-8.16 Fix: pnl account name for perp symbols over 12 characters"
id: OXB-8.16
kind: phase
plan: OXB-8
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-8-14
blocked_by: []
fixes: OXB-8.12
specs: [FUT-1, RSK-1, RSK-20, RSK-30]
created: 2026-12-09
updated: "2026-12-09"
order: 16
started: "2026-12-09"
finished: "2026-12-09"
minutes: 5
---

# OXB-8.16 Fix: pnl account name for perp symbols over 12 characters

Plan: [OXB-8](./plan) · found by [OXB-8.12](./phase-12-test-pnl-margin-liquidation-funding-tables)

## Bug

- Failing test: apps/rust-api/crates/app/tests/futures_flows.rs › a_market_with_a_twenty_character_symbol_settles
- Expected: a closing fill on a 16-character symbol settles and the projector moves on
- Actual: The ledger's system account names are ^[a-z_]+(:[A-Z0-9]{2,12})?$ but FUT-11 allows perp symbols of up to 20 characters, so pnl:<SYMBOL> of a symbol longer than 12 characters violates ledger_accounts_system_name: the first realized PnL of that market fails its record and the projector retries it forever, blocking every symbol of the shard.: projector: retrying INTERNAL Check constraint ledger_accounts_system_name violated, forever

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-8.12.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-8.12 reruns the tests -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 5m: pnl_account hashes symbols over 12 chars to a 12-char suffix; projector parks permanent (4xx) refusals in futures_parked_answers with alert futures_projector_parked, FUT-13. Test helper futures_flows.rs:407 reads pnl:{symbol} literally and must use pnl_account (for OXB-8.12); the projector side passes
