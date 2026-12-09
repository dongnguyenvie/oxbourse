---
title: "OXB-6.12 Fix: Native transfer gas from eth_estimateGas, not a fixed 21000"
id: OXB-6.12
kind: phase
plan: OXB-6
status: done
area: rust
model: haiku
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-12
blocked_by: []
fixes: OXB-6.11
specs: [WAL-0, WAL-10, WAL-20, WAL-30]
created: 2026-12-09
updated: "2026-12-09"
order: 12
started: "2026-12-09"
finished: "2026-12-09"
minutes: 5
---

# OXB-6.12 Fix: Native transfer gas from eth_estimateGas, not a fixed 21000

Plan: [OXB-6](./plan) · found by [OXB-6.11](./phase-11-test-anvil-end-to-end-deposit)

## Bug

- Failing test: crates/app/tests/wallet_anvil.rs with the anvil --hardfork osaka pin removed (anvil default latest)
- Expected: the ERC-20 gas top-up to a fresh deposit address, and a withdrawal to a never-used address, are mined with status 1
- Actual: Native transfers (withdrawals, gas top-ups) are signed with a fixed NATIVE_TRANSFER_GAS of 21000; from Amsterdam (EIP-8037 state gas) a transfer that creates the recipient account needs more: status 0, out of gas at 21000 (debug_traceTransaction); the top-up fails and is signed again every pass, the hot wallet paying gas each time; a withdrawal to a fresh address fails

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-6.11.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-6.11 reruns the tests -->

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 5m: Every transfer's gas is eth_estimateGas +20% (21000..1M); a reverting estimate fails the withdrawal with hold released; stored with signed bytes.
