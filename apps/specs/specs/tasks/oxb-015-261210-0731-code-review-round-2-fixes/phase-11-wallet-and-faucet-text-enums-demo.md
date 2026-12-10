---
title: "OXB-15.11 Wallet and faucet: text enums, demo credits after the faucet, dead code"
id: OXB-15.11
kind: phase
plan: OXB-15
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-15-11
blocked_by: [OXB-15.9]
specs: [ENG-104, ENG-402, FCT-12]
created: 2026-12-10
updated: "2026-12-10"
order: 11
started: "2026-12-10"
finished: "2026-12-10"
minutes: 18
---

# OXB-15.11 Wallet and faucet: text enums, demo credits after the faucet, dead code

Plan: [OXB-15](./plan)

## Goal

Wallet tables use `text` + CHECK like the ledger, the spec decides what happens to faucet credits when the faucet is switched off, and wallet/faucet dead code and duplicates are gone.

## Owner decision (2026-12-10)

Faucet-granted balances stay non-withdrawable forever, also after DEMO_FAUCET_ENABLED is switched off.

## Spec

ENG-104, ENG-402, FCT-12; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P2** `apps/rust-api/migrations/20261209181500_wallet_withdrawals.sql` (`CREATE TYPE "wallet_withdrawal_status" AS ENUM`), `20261209181700_wallet_deposits.sql:8`, `20261209181720_wallet_sweeps.sql:15-16` still use Postgres enums; queries cast `$12::wallet_withdrawal_status` (`apps/rust-api/crates/modules/wallet/src/infra/mod.rs:429`). The ledger was converted (`20261210190100_ledger_text_enums_no_asset_fk.sql`); owner decision: money tables are TEXT + CHECK from `packages/core`.
- **P2** FCT-12 blocks withdrawals only while `DEMO_FAUCET_ENABLED` is true: restart a testnet deploy with the flag off and faucet credits withdraw as real Sepolia coins. Either keep faucet-granted balances non-withdrawable or state in FCT-12 that this is accepted.
- **P3** `apps/rust-api/crates/modules/wallet/src/infra/mod.rs:47-85` (`AssetNetworkRow` and its `TryFrom`) is dead since OXB-14.37; its helpers `opt_amount`, `small` (`:39-45`) duplicate `domain/registry.rs:87-98`; `#[allow(dead_code)] jobs` at `apps/rust-api/crates/modules/wallet/src/app/mod.rs:309-311` is never read; `day_start` exists twice (`apps/rust-api/crates/modules/wallet/src/domain/withdrawal.rs:166`, `apps/rust-api/crates/modules/faucet/src/domain/mod.rs:86`).

## Expected

A new migration (`pnpm gen rust:migration wallet text-enums`) converting the three types to `text` + CHECK with values from `packages/core`; FCT-12 decided and implemented; the dead code removed and `day_start` in `oxb_kernel_core`.

## Files owned

- Create: `apps/rust-api/migrations/<ts>_wallet_text_enums.sql`
- Modify: `apps/rust-api/crates/modules/wallet/src/infra/mod.rs`, `apps/rust-api/crates/modules/wallet/src/domain/withdrawal.rs`, `apps/rust-api/crates/modules/faucet/src/domain/mod.rs`, `apps/rust-api/crates/kernel/core/src/` (time helper), `apps/specs/specs/oxbourse/faucet.md` (FCT-12)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`

## Notes

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 18m: Wallet enums are text + CHECK (20261210211301); FCT-12: any faucet grant stops every withdrawal for good (coordinator decision), boot warns when the flag is off; day_start in oxb_kernel_core, dead code removed; admin withdrawals page has Replace fee and Mark failed. gates:rust, gates:web pass; DB tests of touched crates: 7 failures on Windows in untouched suites (copytrading_flows 4: profit share settlement 'a copy of the wallet is in flight'; paper_http: ns vs us timestamp; run, users_auth_flows: need kill / uuidgen); wallet_anvil skipped (no anvil).
