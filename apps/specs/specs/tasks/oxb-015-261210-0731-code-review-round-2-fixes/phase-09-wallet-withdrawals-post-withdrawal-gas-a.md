---
title: "OXB-15.9 Wallet withdrawals: post withdrawal gas; a staff operation for stuck withdrawals"
id: OXB-15.9
kind: phase
plan: OXB-15
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-15-9
blocked_by: [OXB-15.8]
specs: [WAL-21, WAL-22, WAL-25, WAL-27, WAL-35, XAD-30, LED-50]
created: 2026-12-10
updated: "2026-12-10"
order: 9
started: "2026-12-10"
finished: "2026-12-10"
minutes: 77
---

# OXB-15.9 Wallet withdrawals: post withdrawal gas; a staff operation for stuck withdrawals

Plan: [OXB-15](./plan)

## Goal

The ledger records every coin the hot wallet burns, and staff can replace or fail a stuck withdrawal so its hold is not locked forever.

## Spec

WAL-21, WAL-22, WAL-25, WAL-27, WAL-35, XAD-30, LED-50; behaviour the spec does not describe is written into it in the same commit (ENG-531).

## Findings

From the round 2 review ([review](./review)), each checked in the code:

- **P1** `apps/rust-api/crates/app/src/adapters/wallet_ledger.rs:95-162` `capture_withdrawal` posts the amount and fee only; gas is posted only for sweeps (`post_sweep_gas`, `:164`), and `apps/rust-api/crates/modules/wallet/src/app/withdrawal_send_job.rs` `confirm_withdrawal` never reads `gas_used` (`:53`). Every withdrawal burns hot-wallet ETH the ledger still counts; WAL-35 drift grows and with `RECON_TOLERANCE` 0 `wallet.chainDrifted` fires after the first withdrawal and never clears.
- **P1** `withdrawal_send_job.rs:374-385` logs `alert=wallet_withdrawal_nonce_used` and leaves the row `signing` "for staff", but `apps/rust-api/crates/modules/wallet/src/http/mod.rs:28-42` has no replace or fail operation (`fail_withdrawal.rs:13`: "no operation exposes it"). A base fee above the 2× cap or an outside nonce use re-sends the same bytes forever, the member's hold stays locked and every later hot-wallet nonce queues behind it.
- **P3** `withdrawal_send_job.rs:438` `lock_withdrawal(self.db.conn(), ...)` and `sweep_job.rs:604,654` `lock_sweep(self.db.conn(), ...)` run on the pool outside a transaction, so no lock is held (harmless today: the callees lock again); remove or move them into the transaction.

## Expected

Post withdrawal gas as a `fee` entry from `fees` to `hot_wallet:<coin>` (key `withdrawal:<id>:gas`) and name it in WAL-22; add `adminReplaceWithdrawal` / `adminFailWithdrawal` (`/v1/admin/wallet/...`, `exchange:wallet_approve`, audited, step-up as the spec decides) written into WAL-25 and XAD-30.

## Files owned

- Modify: `apps/rust-api/crates/app/src/adapters/wallet_ledger.rs`, `apps/rust-api/crates/modules/wallet/src/app/{withdrawal_send_job,fail_withdrawal,sweep_job}.rs`, `apps/rust-api/crates/modules/wallet/src/app/mod.rs` (new use cases only), `apps/rust-api/crates/modules/wallet_port/src/lib.rs`
- Create: `apps/rust-api/crates/modules/wallet/src/http/admin_replace_withdrawal.rs`, `admin_fail_withdrawal.rs` (`pnpm gen rust:operation`), `apps/rust-api/crates/modules/wallet/src/app/admin_*` use cases
- Modify: `apps/specs/specs/oxbourse/wallet.md` (WAL-22, WAL-25), `apps/specs/specs/oxbourse/trading-admin.md` (XAD-30)

## Steps

1. Generators first where one covers the change (`pnpm gen --help`), then hand edits.
2. Fix each finding above; cite the spec rule in the code.

## Acceptance

- [x] Finding 1 no longer holds (re-check its file:line).
- [x] Finding 2 no longer holds (re-check its file:line).
- [x] Finding 3 no longer holds (re-check its file:line).

## Gates

- [x] `pnpm gates:rust`
- [x] `pnpm format:check`

## Notes

- Gas: a mined withdrawal (confirmed or reverted) posts `withdrawal:<id>:gas` through the shared `Funds::post_gas` (`ChainGas`, the former `SweepGas`); fee caps and gas limit are stored on the row (migration `20261210200900_wallet_withdrawal_gas_replace`), with `gas_fee` / `gas_entry_id`.
- `adminReplaceWithdrawal` re-signs at the same nonce with tip and cap ≥ 9/8 of the stored ones; replaced hashes are kept and tracked, so whichever mines confirms. `adminFailWithdrawal` fails `approved` at once, and `signing` / `broadcast` only when the node answers nonce-too-low and none of its hashes has a receipt; otherwise `WITHDRAWAL_NOT_PENDING` (no new problem code, no web change). No step-up: staff sessions (WAL-25).
- Pool-level locks removed: `track_withdrawal` reads the network from the signed row; sweeps read through a new non-locking `SweepStore::sweep`.
- Test: `crates/app/tests/wallet_withdrawal_gas.rs` (DB, scripted node); fails without the gas posting.

## Log

- 2026-12-10 todo → in-progress (Dong Nguyen)
- 2026-12-10 in-progress → done (Dong Nguyen) in 1h 17m: withdrawal gas posted (withdrawal:<id>:gas) on confirm and revert; adminReplaceWithdrawal / adminFailWithdrawal (WAL-25, XAD-30); pool-level locks removed; migration 20261210200900; DB test wallet_withdrawal_gas
