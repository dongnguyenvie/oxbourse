---
title: "OXB-6.4 Chain watcher: deposits, confirmations, reorg window, crediting"
id: OXB-6.4
kind: phase
plan: OXB-6
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-4
blocked_by: [OXB-6.1, OXB-6.3, OXB-3.4]
specs: [WAL-11, WAL-12, WAL-13]
created: 2026-12-09
updated: "2026-12-09"
order: 4
started: "2026-12-09"
finished: "2026-12-09"
minutes: 19
---

# OXB-6.4 Chain watcher: deposits, confirmations, reorg window, crediting

Plan: [OXB-6](./plan)

## Goal

Deposits are credited exactly once after confirmations.

## Spec

WAL-11, WAL-12, WAL-13; written in this commit: WAL-11..13 detailed (job, cursor, scan, keys,
crediting entry, states, reorg window and alert), WAL-26 `UNTRADED_DEPOSIT` from credited deposits
(ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/modules/wallet/src/{domain/chain_watch.rs,domain/jobs.rs,app/chain_watch_job.rs,app/publish_deposit_reorged.rs,infra/chain_watch.rs,infra/chain_reader.rs}`,
  `apps/rust-api/crates/modules/wallet_port/` (event `wallet.depositReorged`),
  `apps/rust-api/migrations/20261209181700_wallet_deposits.sql`
- Modify: `apps/rust-api/crates/modules/wallet/{Cargo.toml,src/lib.rs,src/app/mod.rs,src/app/create_withdrawal.rs,src/domain/mod.rs,src/infra/mod.rs}`,
  `apps/rust-api/crates/infra/chain/src/{client.rs,types.rs,lib.rs}` (native transfers of a block,
  receipt status), `apps/rust-api/crates/kernel/config/src/{groups.rs,lib.rs,validate.rs}` (group
  `Chain`), `apps/rust-api/.env.example`,
  `apps/rust-api/crates/app/src/{adapters/wallet_ledger.rs,adapters/noop.rs,adapters/mod.rs,modules/wallet.rs}`,
  `apps/rust-api/crates/modules/users/src/domain/registry.rs`, `apps/rust-api/Cargo.lock`,
  `apps/specs/specs/oxbourse/wallet.md`

## Steps

1. `pnpm gen rust:job wallet chain-watch --cron "* * * * *"` (then the 6-field `*/15 * * * * *`),
   `pnpm gen rust:event wallet depositReorged`, `pnpm gen rust:migration wallet deposits` (renamed
   to `20261209181700`, after 6.3's `181600`).
2. Migration: `wallet_deposit_status` enum, `wallet_deposits` (unique idempotency key),
   `wallet_chain_cursors`, `wallet_chain_blocks` (reorg window).
3. Chain crate: `block_with_transfers` (native value transfers of a block) and
   `transaction_succeeded` (receipt status).
4. Config group `Chain`: `CHAIN_RPC_URL`, `CHAIN_ID` (non-Sepolia refused without
   `WALLET_ALLOW_MAINNET`), `CHAIN_WATCH_BATCH_BLOCKS`, `CHAIN_WATCH_START_BLOCK`.
5. Domain rules (keys, WAL-3 truncation, `below_minimum`, confirmations, scan range, window); use
   case `run_chain_watch`: reorg check → scan → record → credit, one transaction on the locked
   cursor; ports `ChainReader` (lazy `oxb_infra_chain` client) and `ChainWatchStore` (Postgres).
6. Ledger credit through `Funds::credit_deposit` (`hot_wallet:<asset>` → member `funding`), the
   `UNTRADED_DEPOSIT` flag from credited deposits through a `Trades` port (`NoTrades` until the
   engines), user-data registry entry, spec text.

## Acceptance

- [x] A transfer to a member's deposit address (ERC-20 log, or a succeeded native transfer) is
      recorded once by `<chainId>:<txHash>:<logIndex|native>`; credited once after the network's
      confirmations in one `deposit` ledger entry, idempotent on `deposit:<key>` (WAL-11, LED-20).
- [x] Below the minimum (or zero after WAL-3 truncation) → `below_minimum`, never credited (WAL-13).
- [x] Reorg in the 64-block window: not-credited deposits above the fork → `dropped`, credited ones
      flagged and `wallet.depositReorged` published with an error log, no automatic reversal,
      cursor back to the fork (WAL-12).
- [x] Ticks never overlap (cursor row `FOR UPDATE SKIP LOCKED`), a failed tick rolls back whole;
      no node configured → no watcher.
- [x] `UNTRADED_DEPOSIT` computed from credited deposits (no-op `NoDepositRisk` replaced).

## Gates

- [x] `pnpm gates:rust` (after merging `plan/oxb-6`).

## Notes

- Files outside the stub's (empty) list, needed for the feature: the chain crate (6.1) gained two
  read methods; the kernel config gained the `Chain` group; `oxb_app` adapters changed
  (`WalletLedger::credit_deposit`, `NoDepositRisk` → `NoTrades`).
- `Providers.deposit_risk: DepositRisk` (6.5) is now `Providers.trades: Trades`
  (`traded_since(user, asset, since)`); the wallet computes the flag from its own deposits. With
  `NoTrades`, every withdrawal of an asset after a credited deposit of it goes to staff review
  (WAL-26 as written) until the trading engines provide trades.
- Deposit credit: debit `hot_wallet:<asset>` (real, `funding`, `available`), credit the member's
  real `funding` `available`; unswept deposit addresses count as hot-wallet holdings (WAL-27).
- For OXB-6.7: the hot wallet's gas top-ups to deposit addresses are native transfers to a member
  address and would be recorded as deposits; the sweep phase must exclude them (e.g. skip
  transfers whose sender is the hot wallet address) in `app/chain_watch_job.rs` `scan`.
- For OXB-6.8: credited deposits are `wallet_deposits.status = 'credited'`; flagged reorgs have
  `reorged_at`.
- For OXB-6.11: the client accepts only chain id 11155111 (WAL-1), so Anvil runs with
  `--chain-id 11155111`; `CHAIN_WATCH_START_BLOCK=0` scans from genesis.
- No staff notification listens to `wallet.depositReorged` yet (notifications / admin alert
  owner).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 19m: wallet.chain-watch every 15s on a locked cursor: reorg check over a 64-block window (dropped / reorged_at + wallet.depositReorged), ERC-20 logs and succeeded native transfers to deposit addresses recorded once by tx+log key, below_minimum, credited after confirmations as one deposit entry hot_wallet:<asset> -> member funding; Chain config group; UNTRADED_DEPOSIT from credited deposits via Trades port
