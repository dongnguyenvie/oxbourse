---
title: "OXB-6.8 Chain reconciliation: liabilities vs hot, cold and unswept balances"
id: OXB-6.8
kind: phase
plan: OXB-6
status: done
area: rust
model: sonnet
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-8
blocked_by: [OXB-6.4, OXB-3.6]
specs: [WAL-27]
created: 2026-12-09
updated: "2026-12-09"
order: 8
started: "2026-12-09"
finished: "2026-12-09"
minutes: 32
---

# OXB-6.8 Chain reconciliation: liabilities vs hot, cold and unswept balances

Plan: [OXB-6](./plan)

## Goal

Mismatch above tolerance alerts staff.

## Spec

WAL-27; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `wallet/src/domain/recon.rs`, `wallet/src/app/recon_job.rs`, `wallet/src/app/publish_chain_drifted.rs`, `wallet/src/infra/recon.rs`, `migrations/20261209181740_wallet_reconciliation.sql`
- Modify: `wallet/src/{lib.rs,app/mod.rs,domain/{mod,jobs}.rs,infra/mod.rs}`, `wallet_port/src/lib.rs`, `ledger/src/{app/ledger.rs,infra/mod.rs}`, `app/src/adapters/wallet_ledger.rs`, `kernel/config/src/groups.rs`, `.env.example`, `wallet.md` (WAL-27, WAL-35)

## Steps

1. Spec WAL-35; config `CHAIN_COLD_ADDRESS`, `RECON_TOLERANCE`; migration for alerts; `Ledger::liabilities` + `Funds::liabilities`; job `wallet.chain-reconcile` hourly with event `wallet.chainDrifted`.

## Acceptance

- [x] A drift above `RECON_TOLERANCE` per network raises one alert (log, event, table row) per excursion.

## Gates

- [x] `pnpm gates:rust`

## Notes

- Liabilities = Σ real-book credit-normal balances of the asset (locked holds include pending withdrawals). Unswept = credited deposits with `swept_at` null (not a per-address RPC read). Transient drift while txs are mined but not final is absorbed by the tolerance. The ledger's own run (LED-53) is not extended: the chain check lives in the wallet job (no cross-module reads).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 32m: WAL-35 chain reconciliation job, alerts, config, ledger liabilities read
