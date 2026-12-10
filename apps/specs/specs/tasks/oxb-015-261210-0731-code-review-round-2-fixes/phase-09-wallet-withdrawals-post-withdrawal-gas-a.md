---
title: "OXB-15.9 Wallet withdrawals: post withdrawal gas; a staff operation for stuck withdrawals"
id: OXB-15.9
kind: phase
plan: OXB-15
status: todo
area: rust
model: opus
brainstorm: no
priority: P1
owner:
branch:
blocked_by: [OXB-15.8]
specs: [WAL-21, WAL-22, WAL-25, WAL-27, WAL-35, XAD-30, LED-50]
created: 2026-12-10
updated: 2026-12-10
order: 9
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

- [ ] Finding 1 no longer holds (re-check its file:line).
- [ ] Finding 2 no longer holds (re-check its file:line).
- [ ] Finding 3 no longer holds (re-check its file:line).

## Gates

- [ ] `pnpm gates:rust`
- [ ] `pnpm format:check`

## Notes

