---
title: "OXB-9.16 Fix: Follow deadlocks between wallet_view available and held"
id: OXB-9.16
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
order: 16
finished: "2026-12-10"
---

# OXB-9.16 Fix: Follow deadlocks between wallet_view available and held

Plan: [OXB-9](./plan) · found by [OXB-9.11](./phase-11-test-mirroring-idempotency-isolation-profit-share)

## Bug

- Failing test: crates/app/tests/copytrading_flows.rs, copytrading_http.rs (every follow)
- Expected: 201 with the wallet view (CPY-15, CPY-76)
- Actual: followLeadTrader of a new wallet blocks until the statement timeout and answers 500: wallet_view reads available() on the follow transaction, which creates the wallet's futures ledger account uncommitted, then held() reads the same account on a second connection (CopytradingMirror::balance opens its own transaction) and waits on that unique index tuple: statement timeout while inserting the ledger_accounts row of Member(walletId); 500 INTERNAL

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

- Found by OXB-9.11 once OXB-9.15 was patched locally. Run: `TEST_DATABASE_URL=<migrated db> cargo test -p oxb_app --test copytrading_http copy_wallet_lifecycle -- --ignored`; un-ignore the tests that name only fixes now done. Validated locally by calling `held()` before `available(tx, ..)` in `UseCases::wallet_view`, so the second connection creates and commits the accounts first; the fix may instead read both on the caller's transaction.

## Log

- 2026-12-10 todo → done: wallet_view reads held() before available(): one lock order
