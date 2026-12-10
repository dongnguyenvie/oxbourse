---
title: "OXB-9.3 Mirroring engine service: sizing, idempotency, isolation, sharding"
id: OXB-9.3
kind: phase
plan: OXB-9
status: done
area: rust
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-3
blocked_by: [OXB-9.2]
specs: [CPY-20, CPY-21, CPY-22, CPY-23, CPY-25]
created: 2026-12-09
updated: "2026-12-09"
order: 3
started: "2026-12-09"
finished: "2026-12-09"
minutes: 13
---

# OXB-9.3 Mirroring engine service: sizing, idempotency, isolation, sharding

Plan: [OXB-9](./plan)

## Goal

Lead fills mirror into copier orders independently.

## Spec

CPY-20, CPY-21, CPY-22, CPY-23, CPY-25; rules not yet specified are written into the spec in the same commit (ENG-531): CPY-26 (accounts, fills, opening and reducing), CPY-27 (fan-out, copies and statuses), CPY-28 (money of a copy, max loss stop, closing wallets).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261210180300_copytrading_mirroring.sql`,
  `apps/rust-api/crates/modules/copytrading/src/domain/mirror.rs`,
  `apps/rust-api/crates/modules/copytrading/src/app/mirror.rs`,
  `apps/rust-api/crates/modules/copytrading/src/infra/mirrors.rs`,
  `apps/rust-api/crates/app/src/adapters/copytrading_mirror.rs`
- Modify (added lines only): copytrading `Cargo.toml`, `lib.rs` (`CopytradingModule::new` takes the
  venue, `background`), `app/mod.rs`, `domain/mod.rs`, `infra/mod.rs`; `crates/app/src/adapters/mod.rs`,
  `crates/app/src/modules/copytrading.rs`, `users/src/domain/registry.rs` (`copy_mirrors`);
  `crates/app/src/adapters/copytrading_ledger_accounts.rs` (the 9.2 stubs: `available`, `refund`,
  `open_positions`, `close_positions`); `copy-trading.md` (CPY-20 line, CPY-26..CPY-28); `Cargo.lock`.

## Steps

1. `pnpm gen rust:migration copytrading mirroring` (renamed to `20261210180300`): `copy_mirror_cursors`,
   `copy_lead_positions`, `copy_mirrors`.
2. Domain `mirror`: split of a lead fill into reducing and opening parts, sizing per mode, lot and tick
   rounding, slippage cap, TP/SL prices, max loss test.
3. App `mirror`: the `MirrorVenue` port and `MirrorEngine` (fan-out per portfolio under its lock,
   per-copier tasks with bounded wake queues, copies worked in fill order, margin moved after the funds
   check, IOC orders keyed by the lead fill, housekeeping of the max loss stop and closing wallets).
4. `oxb_app`: `CopytradingMirror` over `futures_trades`, `futures_markets`, `futures_positions`, the
   ledger and the futures use cases; `CopytradingAccounts` implements `open_positions` /
   `close_positions` and sweeps the wallet's futures account before a refund.

## Acceptance

- [x] A lead fill writes one copy per active wallet created before it, once (unique per wallet and
      lead fill), in the transaction that moves the per-shard cursor (CPY-22, CPY-25, CPY-27).
- [x] Copies are sized per CPY-11 and rounded to the lot; below min notional `skipped_min_notional`;
      short funds `skipped_margin` after checking `copy:<walletId>` before any debit (CPY-21, CPY-28).
- [x] Mirrored orders go through `placeFuturesOrder` as IOC limits at the slippage cap keyed
      `copy:<leadFillKey>:<r|o>` (CPY-21, CPY-22).
- [x] Each copier works on its own task; its errors are recorded on its copy (CPY-23).
- [x] `open_positions` / `close_positions` are real; max loss stop and closing of `unfollowing` /
      `detached` wallets run in housekeeping (CPY-13, CPY-18).

## Gates

- [x] `pnpm gates:rust`; `pnpm lint:spec` 0 duplicates.

## Notes

- Decision: a lead portfolio trades from its own futures account keyed by the portfolio id (CPY-2,
  CPY-26); nothing yet lets the lead trader place orders or move funds as that account (a later phase:
  portfolio funding and a trading account switch). The benchmark (OXB-9.10) can place lead orders with
  `member_id` = portfolio id. If the coordinator prefers the lead's own member account, only
  `MirroredPortfolio` / the fan-out account changes.
- The engine runs as the copytrading module's background tasks (like the futures projectors), not a
  separate `copier` binary; any number of processes may run it (per-portfolio advisory lock, per-wallet
  `FOR UPDATE SKIP LOCKED`). A `copier` entry in `service.rs` is left for a later phase.
- `COPY_MAX_SLIPPAGE_BPS` is the constant `domain::mirror::COPY_MAX_SLIPPAGE_BPS` (50), not yet an env
  setting.
- The lead's futures balance for `fixed_ratio` is read at fan-out and stored on the copy, so the copy is
  deterministic once fanned out; it is the balance at fan-out, not at the exact fill.
- No copier operation lists copies (`copy_mirrors`) yet: OXB-9.7 (my copies, history) needs a
  `listMyCopyMirrors`-style read.
- OXB-9.4: wallets closing after their last position go through `unfollow_lead_trader`, so the profit
  share taken in `close_wallet` applies there too. `CopyAccounts::refund` sweeps the wallet's futures
  account into `copy:<walletId>` first.
- Tests (sizing, idempotency, isolation) belong to OXB-9.11; the ignored stub is in `domain/mirror.rs`.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 13m: Mirroring engine: copy_mirrors queue with per-shard cursors and lead positions, sizing per mode with lot/min-notional/margin skips, IOC copies keyed by lead fill through placeFuturesOrder, per-copier tasks, portfolio-lock sharding, max loss stop and closing wallets; CopyAccounts open/close positions; CPY-26..CPY-28
