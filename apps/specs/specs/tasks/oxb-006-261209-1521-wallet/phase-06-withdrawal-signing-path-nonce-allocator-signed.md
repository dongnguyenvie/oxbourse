---
title: "OXB-6.6 Withdrawal signing path: nonce allocator, signed tx stored before broadcast, confirm"
id: OXB-6.6
kind: phase
plan: OXB-6
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-6
blocked_by: [OXB-6.2, OXB-6.5, OXB-6.1]
specs: [WAL-22, WAL-25, WAL-32]
created: 2026-12-09
updated: "2026-12-09"
order: 6
started: "2026-12-09"
finished: "2026-12-09"
minutes: 38
---

# OXB-6.6 Withdrawal signing path: nonce allocator, signed tx stored before broadcast, confirm

Plan: [OXB-6](./plan)

## Goal

Retries rebroadcast the same transaction; nonces never collide.

## Spec

WAL-22, WAL-25, WAL-32; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261209181701_wallet_withdrawal_signing.sql`,
  `apps/rust-api/crates/modules/wallet/src/app/withdrawal_send_job.rs`,
  `apps/rust-api/crates/modules/wallet/src/domain/signing.rs`,
  `apps/rust-api/crates/modules/wallet/src/infra/withdrawal_send.rs`
- Modify: `apps/rust-api/crates/infra/chain/src/{lib,client,types}.rs` (one `Address`, receipts,
  nonces, fees, gas estimate, raw send), `apps/rust-api/crates/infra/signer/{Cargo.toml,src/types.rs,src/remote.rs}`
  (re-exports the chain `Address`), `apps/rust-api/crates/kernel/platform/{Cargo.toml,src/lib.rs}`
  (`Deps::signer`), `apps/rust-api/crates/app/{Cargo.toml,src/drivers.rs,src/adapters/wallet_ledger.rs}`
  (signer driver by `SIGNER`, `Funds::capture_withdrawal`), the wallet module (`lib.rs`,
  `Cargo.toml`, `app/mod.rs`, `app/create_withdrawal.rs`, `domain/{mod,jobs,withdrawal}.rs`,
  `infra/{mod,chain_reader}.rs`, `http/schemas.rs` `txHash`), `apps/specs/specs/oxbourse/wallet.md`
  (WAL-22, WAL-25, WAL-32)

## Steps

1. `pnpm gen rust:migration wallet withdrawal_signing`: `wallet_nonces` and the signed-tx columns.
2. Unify `Address` (chain crate owns it, signer re-exports); chain client gains `receipt`,
   `transaction_count`, `fees`, `estimate_gas`, `send_raw_transaction`.
3. `Deps::signer` built by `oxb_app` from `SIGNER` (mock / remote, production refuses mock).
4. Job `wallet.withdrawal-send`: sign under the nonce lock and store before broadcast, broadcast,
   rebroadcast the same bytes, confirm (capture hold) or fail (release hold).
5. Spec WAL-22, WAL-25, WAL-32 written out.

## Acceptance

- [x] An `approved` withdrawal is signed once, its raw bytes, hash and nonce stored in the
      transaction that moves it to `signing`; broadcast only after commit (WAL-25).
- [x] Nonces come from `wallet_nonces` locked `FOR UPDATE`; unique per sending address (WAL-25).
- [x] Retries send the stored bytes; a known transaction counts as sent (WAL-25).
- [x] Final receipt: `confirmed` with hold captured (hot wallet + `fees`); reverted: `failed`,
      hold released (WAL-21, WAL-26).
- [x] Audit row `wallet.withdrawal.sign` and the signer audit log (WAL-32).

## Gates

- [x] `pnpm gates:rust`

## Notes

- Staff replacement of a stuck transaction (same nonce, higher fee) is not built: WAL-25 makes it a
  staff action; a nonce used by another transaction logs `alert=wallet_withdrawal_nonce_used`.
- OXB-6.7 (sweeps, gas top-ups from the hot wallet) must take nonces from the same
  `wallet_nonces` allocator (`SendStore::lock_nonce` / `set_nonce`).
- Web (OXB-6.9, OXB-6.10): withdrawals now carry `txHash` (nullable).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 38m: wallet.withdrawal-send every 15s: sign approved withdrawals under the wallet_nonces FOR UPDATE allocator, store raw/hash/nonce before broadcast, rebroadcast same bytes, confirm with hold capture (hot_wallet + fees) or fail on revert (hold released); Deps::signer (mock/remote by SIGNER); one Address in oxb_infra_chain re-exported by the signer; chain client receipts/nonces/fees/estimate/raw send; audit wallet.withdrawal.sign; txHash on withdrawals; WAL-22/25/32 written
