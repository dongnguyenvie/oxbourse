---
title: OXB-6.7 Sweeps with gas top-up and hot/cold limits
id: OXB-6.7
kind: phase
plan: OXB-6
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-7
blocked_by: [OXB-6.2, OXB-6.4]
specs: [WAL-23, WAL-24]
created: 2026-12-09
updated: "2026-12-09"
order: 7
started: "2026-12-09"
finished: "2026-12-09"
minutes: 30
---

# OXB-6.7 Sweeps with gas top-up and hot/cold limits

Plan: [OXB-6](./plan)

## Goal

Deposit addresses sweep to the hot wallet; alerts above the hot limit.

## Spec

WAL-23, WAL-24, WAL-33 (new: the sweep path), WAL-34 (new: the hot wallet limit alert); rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261209181720_wallet_sweeps.sql`,
  `apps/rust-api/crates/modules/wallet/src/{domain/sweep.rs,app/sweep_job.rs,app/publish_hot_wallet_over_limit.rs,infra/sweeps.rs}`
- Modify: `apps/rust-api/crates/modules/wallet/src/{lib.rs,app/mod.rs,app/withdrawal_send_job.rs,domain/mod.rs,domain/jobs.rs,infra/mod.rs,infra/withdrawal_send.rs}`,
  `apps/rust-api/crates/modules/wallet_port/src/lib.rs` (event `wallet.hotWalletOverLimit`),
  `apps/rust-api/crates/app/src/adapters/wallet_ledger.rs` (`Funds::post_sweep_gas`),
  `apps/rust-api/crates/infra/chain/src/{types.rs,client.rs}` (`Receipt.effective_gas_price`),
  `apps/specs/specs/oxbourse/wallet.md` (WAL-23, WAL-24, WAL-33, WAL-34)

## Steps

1. `pnpm gen rust:job wallet sweep --cron "* * * * *"`, `pnpm gen rust:event wallet hotWalletOverLimit`,
   `pnpm gen rust:migration wallet sweeps` (renamed to `20261209181720` so it sorts after 6.6's
   `20261209181701` and leaves room for parallel phases).
2. Migration: `asset_networks.sweep_min` / `hot_wallet_max` (ledger minor units, null = off),
   `wallet_sweeps` (kind `sweep` / `gas_top_up`, `signed → broadcast → confirmed | failed`, one
   open transaction per deposit address), `wallet_deposits.sweep_id` / `swept_at`,
   `wallet_hot_wallet_alerts`.
3. Domain rules (`domain/sweep.rs`): native sweep value, ERC-20 gas or top-up, hot limit, gas paid.
4. Job `wallet.sweep` (every minute, one attempt): follow open transactions (broadcast,
   rebroadcast, close with gas posted), hot limit alerts, sign sweeps / top-ups with nonces from the
   `wallet_nonces` allocator of 6.6.
5. Ledger adapter: gas as one `fee` entry `fees` → `hot_wallet:<coin>`, key `sweep:<id>:gas`.
6. Spec WAL-33, WAL-34; WAL-23 / WAL-24 point at them.

## Acceptance

- [x] A deposit address whose unswept credited deposits reach `sweep_min` is swept to the hot wallet
      (native: balance less gas; ERC-20: `transfer` after a confirmed gas top-up from the hot wallet).
- [x] Every transaction is signed through the `Signer` with an allocator nonce and stored before it
      is sent; one open transaction per deposit address.
- [x] The gas of each mined transaction is posted once as a `fee` expense; no member balance moves.
- [x] Above `hot_wallet_max` one alert per excursion (`wallet.hotWalletOverLimit` + error log).

## Gates

- [x] `pnpm gates:rust`, after merging `plan/oxb-6`.

## Notes

- Outside the wallet module: `infra/chain` `Receipt` gained `effective_gas_price` (the exact gas
  expense); `app/adapters/wallet_ledger.rs` implements `Funds::post_sweep_gas`.
- Follow-up (assets module, XAD-12): `sweep_min` and `hot_wallet_max` are registry columns that no
  admin operation edits yet; until `adminUpdateAssetNetwork` takes them they are set in SQL, and
  while null nothing is swept and no limit alerts.
- No staff notification listens to `wallet.hotWalletOverLimit` yet (notifications module).
- A sweep transaction the node keeps refusing stays `signed` and blocks its address (and a stuck
  top-up the hot wallet's later nonces), as for withdrawals (WAL-25: replacement is a staff action).
- OXB-6.8 (reconciliation) can read `wallet_deposits.swept_at IS NULL` for unswept balances.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 30m: wallet.sweep job: native and ERC-20 sweeps to the hot wallet with gas top-ups from the hot wallet, allocator nonces, signed tx stored before broadcast, gas posted as fee expense, hot_wallet_max alert (wallet.hotWalletOverLimit); WAL-33, WAL-34
