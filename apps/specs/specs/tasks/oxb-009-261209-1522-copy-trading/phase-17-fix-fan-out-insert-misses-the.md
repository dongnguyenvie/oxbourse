---
title: "OXB-9.17 Fix: Fan-out INSERT misses the slippage_bps value"
id: OXB-9.17
kind: phase
plan: OXB-9
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner:
branch:
blocked_by: []
fixes: OXB-9.11
specs: [CPY-1, CPY-20, CPY-30]
created: 2026-12-10
updated: "2026-12-10"
order: 17
finished: "2026-12-10"
---

# OXB-9.17 Fix: Fan-out INSERT misses the slippage_bps value

Plan: [OXB-9](./plan) · found by [OXB-9.11](./phase-11-test-mirroring-idempotency-isolation-profit-share)

## Bug

- Failing test: crates/app/tests/copytrading_flows.rs (every mirroring test), cargo bench mirror_latency
- Expected: one pending copy per active wallet with the portfolio's slippage cap
- Actual: Every fan-out of a lead fill fails: infra::mirrors::fan_out inserts into 20 columns of copy_mirrors (slippage_bps last) but selects 19 expressions, so Postgres answers 42601 INSERT has more target columns than expressions and no copy is ever written (the slippage cap $13 is bound and never used, CPY-27, CPY-74): 500 INTERNAL 42601 on MirrorEngine::fan_out

## Files owned

- Modify: <!-- the implementation files the fix touches; not the tests -->

## Steps

1. Reproduce from the failing test above (read it; run only that test if it is quick).
2. Fix the implementation code, never the test; a wrong test goes in *Notes* for OXB-9.11.
3. A failure caused by the environment (a missing generated file, a service not running) is not this
   bug: rebuild it and say so in *Notes*.

## Gates

- [ ] <!-- fast checks only (`pnpm gates:rust`); OXB-9.11 reruns the tests -->

## Notes

- Found by OXB-9.11. Run: `TEST_DATABASE_URL=<migrated db> cargo test -p oxb_app --test copytrading_flows mirrors_fixed_ratio_and_fixed_amount -- --ignored`; un-ignore the tests that name only fixes now done. Validated locally by adding `$13` as the last select expression in `infra::mirrors::fan_out`; the CPY-24 bench hits it too once its seed is fixed (OXB-9.20).

## Log

- 2026-12-10 todo → done: fan_out selects $13 (slippage_bps) as the 20th expression
