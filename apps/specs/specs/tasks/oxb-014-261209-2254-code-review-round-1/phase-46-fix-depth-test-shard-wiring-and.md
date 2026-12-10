---
title: "OXB-14.46 Fix: depth test shard wiring and ledger account reader"
id: OXB-14.46
kind: phase
plan: OXB-14
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: []
fixes: OXB-14.31
specs: [FUT-20, MKD-20, RSK-21, ENG-583]
created: 2026-12-10
updated: "2026-12-10"
order: 46
finished: "2026-12-10"
---

# OXB-14.46 Fix: depth test shard wiring and ledger account reader

Plan: [OXB-14](./plan) · found by [OXB-14.31](./phase-31-test-regressions-for-the-p0-and)

## Bug

- Failing test: `crates/app/tests/futures_flows.rs` `the_depth_snapshot_follows_the_book`
  ("the depth feed did not catch up").
- Expected: the perp feed of the test market's shard runs, so the snapshot follows the book
  (FUT-20, MKD-20).
- Actual: since OXB-14.41 the feeds follow the shards of `ENGINE_SHARDS`, and the harness runs a
  random shard it never configured, so no feed read it.
- Also: `crates/app/src/adapters/futures_risk_book.rs` ran SQL on the ledger's tables (ENG-583).

## Files owned

- Modify: `crates/app/tests/futures_flows.rs`, `crates/app/src/adapters/futures_risk_book.rs`,
  `crates/modules/ledger_port`, `crates/modules/ledger/src/{app,infra}`

## Steps

1. The test harness puts its market and shard in `ENGINE_SHARDS`; no timeout changes. Production
   wiring was right.
2. `ledger_port` declares `AccountReader` (balance, and entries newest first); `oxb_mod_ledger::Accounts`
   implements it with the queries in `infra/accounts_read.rs`; the adapter maps types only.

## Gates

- [x] `pnpm gates:rust` (includes `check:structure`), `pnpm lint:spec`, `cargo test --workspace` on
  Postgres.

## Notes

The copytrading fixture of the original brief was already fixed on `plan/oxb-14` (1581f308).

## Log

- 2026-12-10 todo → done: depth test configures its shard; insurance fund reads behind ledger_port::AccountReader
