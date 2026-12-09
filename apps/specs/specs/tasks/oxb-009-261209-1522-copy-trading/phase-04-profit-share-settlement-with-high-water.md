---
title: OXB-9.4 Profit-share settlement with high-water mark
id: OXB-9.4
kind: phase
plan: OXB-9
status: done
area: rust
model: opus
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-4
blocked_by: [OXB-9.2]
specs: [CPY-30, CPY-31]
created: 2026-12-09
updated: "2026-12-09"
order: 4
started: "2026-12-09"
finished: "2026-12-09"
minutes: 19
---

# OXB-9.4 Profit-share settlement with high-water mark

Plan: [OXB-9](./plan)

## Goal

Daily and unfollow settlement entries.

## Spec

CPY-30, CPY-31; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261210010400_copytrading_profit_shares.sql`; in `crates/modules/copytrading/src`: `domain/profit_share.rs`, `domain/jobs.rs`, `infra/profit_shares.rs`, `app/profit_share.rs`, `app/settle_profit_shares_job.rs`
- Modify: the copytrading module's `lib.rs` (`Module::jobs`), `Cargo.toml` (`oxb_infra_queue`, `tracing`) and `apps/rust-api/Cargo.lock` (those two lines), `app/mod.rs`, `domain/mod.rs`, `infra/mod.rs` (registration lines only), `app/unfollow_lead_trader.rs` (settle before the refund); `crates/modules/users/src/domain/registry.rs` (`copy_profit_shares`); `apps/specs/specs/oxbourse/copy-trading.md` (CPY-18 wording, CPY-33, CPY-34)

## Steps

1. `pnpm gen rust:job copytrading settle-profit-shares --cron "0 0 * * *"`; `pnpm gen rust:migration copytrading profit_shares` (renamed to the reserved timestamp `20261210010400`).
2. Spec CPY-33, CPY-34; domain rule `settle(equity, hwm, rate)`; repository; `settle_profit_share` on the caller's transaction; the daily job; the close and detach settlements in `unfollow_lead_trader.rs`.

## Acceptance

- [x] Daily job and unfollow settle the share above the high-water mark in one balanced `transfer` entry keyed `copy-share:<portfolioId>:<copierId>:<period>`, recorded once per period, the mark moving up only after settlement; the close takes the share before the refund. CPY-30, CPY-31, CPY-33, CPY-34.

## Gates

- [x] `pnpm gates:rust`

## Notes

- Realized funds = `CopyAccounts::available` of the copy wallet (CPY-33). When OXB-9.3 moves position margin out of the available balance, positions count nothing, so a share can only be understated while a position is open, never overstated; the close takes the rest. If 9.3 wants margin counted, it adds a port read and `app/profit_share.rs` uses it.
- The share is paid with `CopyAccounts::refund` (copy wallet → a member's futures wallet), here to the lead trader; the port is unchanged.
- `settle_profit_share` is `pub(crate)` on `UseCases`: when 9.3 closes an `unfollowing` wallet that turned flat it goes through `close_wallet`, which settles first (a `detached` wallet takes none).
- The rate is the portfolio's current `profitShareBps` at settlement (CPY-34); snapshotting it at follow would need a column on `copy_wallets` (open question for the plan).
- `copy_profit_shares` (indexed by lead) serves the lead dashboard's earned shares (OXB-9.7); no read operation in this phase.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 19m: Profit share with high-water mark: daily job copytrading.settle-profit-shares (00:00 UTC) and close/detach settlements in unfollow, one copy-share transfer entry per (portfolio, copier, period), copy_profit_shares record, CPY-33, CPY-34
