---
title: "OXB-9.20 Fix: Mirroring p99 on the real ledger adapter misses CPY-24; bench seed broken"
id: OXB-9.20
kind: phase
plan: OXB-9
status: todo
area: rust
model: opus
brainstorm: no
priority: P2
owner:
branch:
blocked_by: []
fixes: OXB-9.11
specs: [CPY-1, CPY-20, CPY-30]
created: 2026-12-10
updated: 2026-12-10
order: 20
---

# OXB-9.20 Fix: Mirroring p99 on the real ledger adapter misses CPY-24; bench seed broken

Plan: [OXB-9](./plan) · found by [OXB-9.11](./phase-11-test-mirroring-idempotency-isolation-profit-share)

## Bug

- Failing test: crates/app/tests/copytrading_latency.rs p99_fill_to_order_for_1000_copiers (cargo test --release -p oxb_app --test copytrading_latency -- --ignored)
- Expected: p99 lead fill to copier order recorded <= 200 ms for 1000 copiers with the real ledger; the bench runs
- Actual: With the real futures-side adapter (CopytradingMirror: ledger reads, copy-margin transfers, sweeps) mirroring one fill to 1000 copiers has p99 about 1.36 s in release (p50 0.73 s) on a local Postgres, against CPY-24's 200 ms; the CPY-24 bench passes (p99 29 ms) only because it answers balance, free, funds and sweep from memory, and it no longer runs as committed: its copy_wallets seed omits the NOT NULL profit_share_bps (23502). Each copy opens separate transactions for balance() and free() (CopytradingMirror::ledger_balance) and one more for sweep() after the copy: p99 1355 ms (release), 1163 ms (debug); bench panics on the wallets seed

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

- Found by OXB-9.11. Run: `TEST_DATABASE_URL=<migrated db> cargo test --release -p oxb_app --test copytrading_latency p99_fill_to_order_for_1000_copiers -- --ignored`; un-ignore the tests that name only fixes now done. (also needs OXB-9.15 and OXB-9.17; local Postgres 17 with fsync off, pool 20, M4). The bench gave p99 29.3 ms locally once its seed listed `profit_share_bps`.

## Log
