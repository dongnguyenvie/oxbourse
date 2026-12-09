---
title: "OXB-11.1 Faucet backend: flag, ledger account, limits, operations"
id: OXB-11.1
kind: phase
plan: OXB-11
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-11-1
blocked_by: []
specs: [FCT-1, FCT-2, FCT-3, FCT-4, FCT-5, FCT-10, FCT-11, FCT-12, FCT-13, FCT-20, FCT-21, FCT-22, FCT-23, FCT-24]
created: 2026-12-09
updated: "2026-12-09"
order: 1
started: "2026-12-09"
finished: "2026-12-09"
minutes: 15
---

# OXB-11.1 Faucet backend: flag, ledger account, limits, operations

Plan: [OXB-11](./plan)

## Goal

The faucet module, its config and flag, the `faucet` ledger kind, the withdrawal refusal and the staff permission are in the API and the contract; 11.2 builds the web on them.

## Spec

FCT-1..5, FCT-10..13, FCT-20..24 (written in this phase), LED-2, XAD-1.

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/modules/faucet/**`, `apps/rust-api/crates/app/src/modules/faucet.rs`, `apps/rust-api/crates/app/src/adapters/faucet_*.rs`, `apps/rust-api/migrations/20261210000000_faucet_grants.sql`, `packages/core/src/enums/faucet.enum.ts`, `packages/core/src/constants/faucet.constant.ts`, `apps/specs/specs/oxbourse/faucet.md`
- Modify: `kernel/config`, `kernel/core` (codes, enums), `modules/ledger` + `ledger_port` (kind), `modules/wallet` (create_withdrawal), `modules/admin_port`, `modules/users` registry, `packages/core` (permissions, rbac, error codes), `.env.example`, ledger.md, trading-admin.md

## Steps

1. Spec FCT rules; `pnpm gen rust:module faucet`, `rust:operation` for the five operations, `rust:migration faucet grants` (renamed to 20261210000000), `core:enum FaucetGrantSource`.
2. Config, use cases, adapters, wallet refusal, permission; gates.

## Acceptance

- [ ] Operations `faucetStatus`, `createFaucetTopup`, `adminGrantFaucet`, `adminGetFaucetStats`, `adminSetFaucetPaused` in `openapi.yaml`
- [ ] Boot refused with the flag on in production; `createWithdrawal` refused with `WITHDRAWALS_DISABLED_DEMO` while on

## Gates

- [ ] `pnpm gates:rust`, `pnpm lint:spec` (0 duplicates), cargo test of the touched crates

## Notes

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 15m: faucet module (faucetStatus, createFaucetTopup, adminGrantFaucet, adminGetFaucetStats, adminSetFaucetPaused), DEMO_FAUCET_ENABLED refused in production, ledger kind faucet, WITHDRAWALS_DISABLED_DEMO, exchange:faucet_grant; gates pass
