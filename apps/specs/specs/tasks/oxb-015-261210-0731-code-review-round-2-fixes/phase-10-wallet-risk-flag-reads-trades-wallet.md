---
title: "OXB-15.10 Wallet risk flag reads trades; wallet alerts reach staff"
id: OXB-15.10
kind: phase
plan: OXB-15
status: todo
area: rust
model: sonnet
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
specs: [WAL-12, WAL-26, WAL-34, WAL-35]
created: 2026-12-10
updated: 2026-12-10
order: 10
---

# OXB-15.10 Wallet risk flag reads trades; wallet alerts reach staff

Plan: [OXB-15](./plan)

## Goal

`UNTRADED_DEPOSIT` is raised only when the member really has not traded since the deposit, and the wallet's staff alert events have listeners.

## Spec

WAL-12, WAL-26, WAL-34, WAL-35; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/app/src/modules/wallet.rs:18` wires `trades: Arc::new(NoTrades)`; `apps/rust-api/crates/app/src/adapters/noop.rs:40-56` always returns `Ok(false)` (`TODO(WAL-26)` with no ticket). Spot, perps and binary exist, yet every member with a credited deposit is flagged on every withdrawal of that asset and lands in staff review.
- **P2** `wallet.depositReorged`, `wallet.hotWalletOverLimit`, `wallet.chainDrifted` (`apps/rust-api/crates/modules/wallet_port/src/lib.rs`) are published but only `app/tests/wallet_anvil.rs` reads them; `apps/rust-api/crates/modules/admin/src/lib.rs:162-172` listens only to `ledger.reconciliationDrifted` (OXB-14.21). A reorged credited deposit (the only net for OXB-15 wallet findings), an over-limit hot wallet or chain drift reach staff only as an error log.

## Expected

A `Trades` adapter that answers from ledger `trade` entries (through `ledger_port`) since the deposit's `credited_at`; admin listeners for the three events raise staff alerts as OXB-14.21 did.

## Files owned

- Create: `apps/rust-api/crates/app/src/adapters/wallet_ledger_trades.rs`
- Modify: `apps/rust-api/crates/app/src/modules/wallet.rs`, `apps/rust-api/crates/app/src/adapters/noop.rs` (remove `NoTrades`), `apps/rust-api/crates/modules/ledger_port/src/lib.rs` (if a query is needed), `apps/rust-api/crates/modules/admin/src/lib.rs`, `apps/rust-api/crates/modules/admin/src/app/` (alert listeners)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`

## Notes

