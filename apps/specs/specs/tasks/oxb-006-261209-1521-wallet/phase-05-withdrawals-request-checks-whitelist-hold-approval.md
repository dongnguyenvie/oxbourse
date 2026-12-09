---
title: "OXB-6.5 Withdrawals: request, checks, whitelist, hold, approval states"
id: OXB-6.5
kind: phase
plan: OXB-6
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-5
blocked_by: [OXB-3.3]
specs: [WAL-20, WAL-21, WAL-26, SEC-9]
created: 2026-12-09
updated: "2026-12-09"
order: 5
started: "2026-12-09"
finished: "2026-12-09"
minutes: 15
---

# OXB-6.5 Withdrawals: request, checks, whitelist, hold, approval states

Plan: [OXB-6](./plan)

## Goal

Withdrawals move through WAL-21 with holds released on failure.

## Spec

WAL-20, WAL-21, WAL-26, SEC-9; written in this commit: WAL-20, WAL-21, WAL-26 detailed, WAL-28
(per-asset limits) and WAL-29 (whitelist) new, SEC-9 (step-up operations), XAD-30 (queue,
four-eyes, interim permission) (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/modules/wallet/**` (module skeleton, withdrawal domain, use cases,
  repository, HTTP), `apps/rust-api/migrations/20261209181500_wallet_withdrawals.sql`,
  `apps/rust-api/crates/app/src/modules/wallet.rs`,
  `apps/rust-api/crates/app/src/adapters/wallet_{admin,auth,ledger,users}.rs`,
  `apps/rust-api/crates/modules/auth/src/app/{step_up,request_step_up_otp,verify_step_up_otp}.rs`,
  `apps/rust-api/crates/modules/auth/src/http/{request_step_up_otp,verify_step_up_otp}.rs`,
  `packages/core/src/enums/wallet.enum.ts`
- Modify: `apps/rust-api/crates/app/{Cargo.toml,src/modules/mod.rs,src/adapters/mod.rs,src/adapters/noop.rs}`
  (one line / one block each), `apps/rust-api/crates/modules/auth/src/{lib.rs,app/mod.rs,http/mod.rs,domain/errors.rs}`,
  `apps/rust-api/crates/kernel/core/src/{codes.rs,enums.rs}`, `packages/core/src/constants/error-code.constant.ts`,
  `packages/core/src/enums/index.ts`, `apps/rust-api/crates/modules/users/src/domain/registry.rs`,
  `apps/rust-api/Cargo.lock`, `apps/specs/specs/oxbourse/{wallet,security,trading-admin}.md`

## Steps

1. `pnpm gen rust:module wallet`; `pnpm gen rust:migration wallet withdrawals` (renamed to
   `20261209181500` so it collides with no other plan's migration); `pnpm gen rust:operation` for
   `createWithdrawal`, `myWithdrawals`, `withdrawAddresses`, `addWithdrawAddress`,
   `removeWithdrawAddress`, `setWithdrawWhitelist`, `adminWithdrawals`, `adminApproveWithdrawal`,
   `adminRejectWithdrawal` (wallet) and `requestStepUpOtp`, `verifyStepUpOtp` (auth);
   `pnpm gen core:enum` for `WithdrawalStatus` and `WithdrawalRiskFlag`.
2. Migration: per-asset `withdraw_daily_limit` / `withdraw_review_threshold` /
   `withdraw_dual_threshold` on `assets`, `wallet_withdraw_settings`, `wallet_withdraw_addresses`,
   `wallet_withdrawals` (status enum, hold id, idempotency key unique per member, approvals).
3. Domain: WAL-21 transitions, EIP-55 checksum (sha3 Keccak-256), minor-unit amount and exact
   chain conversion (WAL-3), min/max, daily limit, risk flags, review and four-eyes routing.
4. Use cases: create (idempotent, step-up, checks under a per-member settings lock, ledger hold of
   amount + fee on the real funding wallet), approve (four-eyes), reject (hold released, audited),
   `fail_withdrawal` (hold released; for OXB-6.6), history and staff queue pages, whitelist CRUD.
5. Auth: step-up code to the member's own email, verify marks `stepup:<user>` for 5 minutes in the
   cache; `step_up_provider` read by the wallet adapter without building the auth module.
6. `oxb_app` adapters: ledger holds, step-up, account age, staff roles, no-op deposit risk.
7. Spec text, user-data registry entries, error codes in `codes.rs` and `packages/core`.

## Acceptance

- [x] `createWithdrawal` refuses without a fresh step-up, a bad EIP-55 address, a disabled asset or
      network, an amount out of range or not exact on chain, a non-whitelisted address, the daily
      limit; holds amount + fee; a repeat key returns the first withdrawal (WAL-20, WAL-25, SEC-9).
- [x] States follow WAL-21: review / four-eyes routing, approve, reject and fail; rejected and
      failed release the hold (WAL-26, LED-11); staff actions audited.
- [x] Whitelist on/off, add (usable after 24 h), remove, all behind step-up (WAL-29).
- [x] OpenAPI lists the 11 operations; `check:schema-names`, `check:enums`, `check:user-data`,
      `check:migrations` pass.

## Gates

- [x] `pnpm gates:rust` (exit 0 on the pinned 1.99.1, after merging `plan/oxb-6`, with
      `check:lint-profile` and `check:deny`).

## Notes

- Toolchain: the plan pins Rust 1.99.1 (`rust-toolchain.toml`); on the newer stable 1.100
  `apalis-redis 0.7.4` no longer compiles (never-type fallback), so the pin matters until the
  queue dependency is bumped.
- `pnpm generate` fails only in apps/web on Orval `INVALID_REFERENCE` (removed moderation
  schemas, known until OXB-1.6 lands); the OpenAPI document itself builds with the new operations.
- Staff withdrawal operations use `admin:write` until OXB-3.9 adds `exchange.wallet.approve`
  (XAD-1); switch `WITHDRAW_APPROVE` in `crates/modules/wallet/src/http/mod.rs` then.
- `IDEMPOTENCY_CONFLICT` comes from OXB-3.4 (`codes.rs`, `packages/core`), taken with the merge of
  `plan/oxb-6`.
- `UNTRADED_DEPOSIT` is wired through the wallet's `DepositRisk` port with the no-op
  `NoDepositRisk` adapter: deposits arrive with OXB-6.4 and trades with the engines.
- OXB-6.3 also creates `crates/modules/wallet` (deposit addresses): the withdrawal code is in its
  own files; on merge keep both sets in `app/mod.rs`, `http/mod.rs`, `domain/mod.rs`, `lib.rs`
  (`WalletModule::new(deps, providers)`), `Cargo.toml`.
- For OXB-6.6: `UseCases::fail_withdrawal` releases the hold; `approved` withdrawals are the
  signing queue; capture of the hold on `confirmed` (to `hot_wallet:<asset>` /
  `withdrawals_pending`) is 6.6's.
- For OXB-6.9 / 6.10: step-up flow is `requestStepUpOtp` → `verifyStepUpOtp`, then the wallet
  operation within 5 minutes (`STEP_UP_REQUIRED` otherwise).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 15m: wallet module: createWithdrawal (EIP-55, min/max, exact chain amount, whitelist, daily limit, hold amount+fee, idempotent), WAL-21 states with review and four-eyes approve/reject, failWithdrawal for 6.6, whitelist ops, SEC-9 step-up operations in auth; spec WAL-20/21/26/28/29, SEC-9, XAD-30
