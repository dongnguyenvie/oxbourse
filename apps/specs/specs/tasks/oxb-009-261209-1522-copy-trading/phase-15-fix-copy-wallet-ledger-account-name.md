---
title: "OXB-9.15 Fix: Copy wallet ledger account name violates ledger_accounts_system_name"
id: OXB-9.15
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
order: 15
finished: "2026-12-10"
---

# OXB-9.15 Fix: Copy wallet ledger account name violates ledger_accounts_system_name

Plan: [OXB-9](./plan) · found by [OXB-9.11](./phase-11-test-mirroring-idempotency-isolation-profit-share)

## Bug

- Failing test: crates/app/tests/copytrading_flows.rs and copytrading_http.rs (every test that follows a portfolio)
- Expected: POST /v1/copy/follows answers 201 and posts copy-fund:<walletId> from the copier to copy:<walletId> (CPY-16)
- Actual: followLeadTrader answers 500 on every follow: the copy wallet funds account copy:<walletId> violates ledger_accounts_system_name (^[a-z_]+(:[A-Z0-9]{2,12})?$), so no copy wallet can be funded and nothing downstream (mirroring, profit share, unfollow) can run: 500 INTERNAL: new row for relation ledger_accounts violates check constraint ledger_accounts_system_name (system_name copy:<uuid>)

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

- Found by OXB-9.11. Run: `TEST_DATABASE_URL=<migrated db> cargo test -p oxb_app --test copytrading_http copy_wallet_lifecycle -- --ignored`; un-ignore the tests that name only fixes now done. OXB-9.16 shows up once this one is fixed (the same follow then blocks). The faucet accounts of the suites use `test_faucet:<HEX12>`, which the constraint accepts. Validated locally by widening the check to also accept `^copy:[0-9a-f-]{36}$`.

## Log

- 2026-12-10 todo → done: Migration 20261210160000 widens ledger_accounts_system_name to accept copy:<uuid>; LED-1 names it
