---
title: "OXB-9.2 Copy wallets: follow, unfollow, modes and controls"
id: OXB-9.2
kind: phase
plan: OXB-9
status: done
area: rust
model: sonnet
brainstorm: no
priority: P2
owner: Dong Nguyen
branch: task/oxb-9-2
blocked_by: [OXB-9.1, OXB-3.5]
specs: [CPY-10, CPY-11, CPY-12, CPY-13, CPY-14]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 0
---

# OXB-9.2 Copy wallets: follow, unfollow, modes and controls

Plan: [OXB-9](./plan)

## Goal

Copiers follow and unfollow with isolated copy wallets.

## Spec

CPY-10, CPY-11, CPY-12, CPY-13, CPY-14; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/migrations/20261210180200_copytrading_copy_wallets.sql`; in `crates/modules/copytrading`: `domain/copy_wallet.rs`, `infra/copy_wallets.rs`, `app/{copy_wallet,follow_lead_trader,unfollow_lead_trader,update_my_copy_wallet,list_my_copy_wallets}.rs`, `http/{copy_wallet_schemas,follow_lead_trader,unfollow_lead_trader,update_my_copy_wallet,list_my_copy_wallets}.rs`; `crates/app/src/adapters/copytrading_ledger_accounts.rs`
- Modify: the copytrading module's `lib.rs`, `app/mod.rs`, `domain/mod.rs`, `infra/mod.rs`, `http/mod.rs` (registration lines only); `crates/app/src/{adapters/mod.rs,modules/copytrading.rs}`; `crates/kernel/core/src/codes.rs` (COPY_* codes); `crates/modules/users/src/domain/registry.rs` (`copy_wallets`); `apps/specs/specs/oxbourse/copy-trading.md` (CPY-15..CPY-18)

## Steps

1. Spec CPY-15..CPY-18; migration `copy_wallets`; repository, use cases and four operations (follow, unfollow, update controls, list); the `CopyAccounts` port and its ledger adapter.

## Acceptance

- [x] Follow funds an isolated copy wallet in one ledger entry; unfollow returns the funds; controls change; list pages. CPY-10..CPY-18.

## Gates

- [x] `pnpm gates:rust`

## Notes

- Copy wallet funds are on ledger system account `copy:<walletId>` (futures wallet, available); the ledger lets system accounts go negative (LED-6), so the engine of OXB-9.3 must check `CopyAccounts::available` before debiting it.
- `CopyAccounts::open_positions` / `close_positions` are stubs (0 / no-op) in `oxb_app` until OXB-9.3 opens positions in copy wallets; it must implement them (market close, `unfollowing` / `detached` wallets close when flat via `unfollow`'s close path).
- OXB-9.4 takes the profit share (CPY-31) before the refund in `close_wallet` (`app/unfollow_lead_trader.rs`).
- The max loss stop (status `stopped`) and TP/SL are enforced by 9.3; this phase stores them.
- Shared files touched with added lines only: module `lib.rs` (`CopytradingModule::new` takes a second port), `app/mod.rs` (`UseCases::new` takes `accounts`), `codes.rs`, `registry.rs`.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 0m: Copy wallets: followLeadTrader, unfollowLeadTrader, updateMyCopyWallet, listMyCopyWallets; copy_wallets migration; ledger-backed CopyAccounts port; CPY-15..CPY-18
