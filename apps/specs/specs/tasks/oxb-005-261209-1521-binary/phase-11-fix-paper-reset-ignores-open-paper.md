---
title: "OXB-5.11 Fix: Paper reset ignores open paper binary stakes"
id: OXB-5.11
kind: phase
plan: OXB-5
status: done
area: rust
model: opus
brainstorm: no
priority: P0
owner: Dong Nguyen
branch: task/oxb-5-11
blocked_by: []
fixes: OXB-5.10
specs: [BIN-1, BIN-12, PAP-1]
created: 2026-12-09
updated: "2026-12-09"
order: 11
started: "2026-12-09"
finished: "2026-12-09"
minutes: 2
---

# OXB-5.11 Fix: Paper reset ignores open paper binary stakes

Plan: [OXB-5](./plan) · found by [OXB-5.10](./phase-10-test-settlement-table-tests-replay-pool)

## Bug

- Failing test: apps/rust-api/crates/app/tests/paper_http.rs › reset_is_refused_while_a_paper_binary_stake_is_open
- Expected: 409 OPERATION_IN_PROGRESS while any paper binary order is open (PAP-6: refused while any paper balance is locked by an open order or stake)
- Actual: resetPaperAccount accepts a reset while the member has an open paper binary stake: the stake moved to the paper binary_pool (BIN-10) instead of a locked balance, so reset_moves sees no lock; the member gets the faucet amount and later the payout on top: 200: funding reset to 10000000000, binary wallet zeroed, the open 500 stake stays in the paper binary_pool and its payout lands after the reset

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-5.10.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-5.10 reruns the tests -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 2m: resetPaperAccount now refuses with 409 OPERATION_IN_PROGRESS while a paper binary stake is open, checked in the reset transaction after the balance rows lock (PaperStakes port, PAP-6 updated)
