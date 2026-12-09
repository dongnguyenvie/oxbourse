---
title: "OXB-6.11 Test: Anvil end-to-end deposit, withdraw, reorg"
id: OXB-6.11
kind: phase
plan: OXB-6
status: done
area: test
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-11
blocked_by: [OXB-6.1, OXB-6.2, OXB-6.3, OXB-6.4, OXB-6.5, OXB-6.6, OXB-6.7, OXB-6.8, OXB-6.9, OXB-6.10, OXB-6.12]
specs: [WAL-11, WAL-12, WAL-25]
created: 2026-12-09
updated: "2026-12-09"
order: 11
started: "2026-12-09"
rerun: yes
minutes: 0
finished: "2026-12-09"
---

# OXB-6.11 Test: Anvil end-to-end deposit, withdraw, reorg

Plan: [OXB-6](./plan)

## Goal

An Anvil-backed suite proves deposits, withdrawals and reorg handling.

## Spec

WAL-11, WAL-12, WAL-25; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

- Create: `apps/rust-api/crates/app/tests/wallet_anvil.rs`
- Modify: `apps/rust-api/crates/app/Cargo.toml` (dev-dependency `oxb_infra_chain`),
  `apps/rust-api/crates/modules/wallet/Cargo.toml` (dev-dependency on the mock signer),
  `apps/rust-api/Cargo.lock`, the OXB-6.11 test stubs of `crates/infra/signer/src/{lib,tx,mock,remote,contract}.rs`
  and `crates/modules/wallet/src/domain/hd.rs`, the Anvil stubs of
  `crates/modules/wallet/src/app/{chain_watch_job,recon_job}.rs`; two plan-6 test drifts:
  `crates/modules/auth/src/lib.rs` (`router_operations` without the step-up operations of
  OXB-6.5) and `crates/kernel/config/src/lib.rs` (`defaults_match_env_example` against the dev
  xpub `.env.example` sets on purpose, OXB-6.3)

## Steps

1. `wallet_anvil.rs`: Anvil (chain id 11155111, `--hardfork osaka`, default dev accounts at run
   time, account 0 the mock signer's hot wallet) and a migrated Postgres (`TEST_DATABASE_URL`);
   skipped without either. HTTP through the app router, the jobs through `UseCases` on the same
   `Deps`.
2. Signer suite (`contract::suite`) for mock and for remote against a stub server with a key made at
   run time; RLP vectors, refusals, hot wallet = Anvil account 0; dev xpub = mock deposit keys.

## Acceptance

- [x] Deposit seen, not credited at 11 confirmations, credited once at 12 (WAL-11)
- [x] Reorg before crediting drops the deposit; after crediting flags it, one `wallet.depositReorged`,
      balance kept (WAL-12)
- [x] Withdrawal: 403 `STEP_UP_REQUIRED`, step-up OTP, idempotent repeat, hold of amount + fee,
      four-eyes (first approval, `SECOND_APPROVER_REQUIRED`, second approval), mock signer, signed
      tx stored with the hot wallet nonce and audited, broadcast, confirmed at 12 with the hold
      captured (WAL-21, WAL-22, WAL-25, WAL-32)
- [x] Withdrawal to a reverting contract fails and releases its hold (WAL-21)
- [x] ERC-20 sweep after a confirmed gas top-up, native sweep, gas posted, no member balance moves,
      hot wallet limit alerted once (WAL-33, WAL-34)
- [x] Reconciliation drift alert once per excursion both ways, cleared back within (WAL-27, WAL-35)

## Gates

- [x] `pnpm gates:rust`; `pnpm format:check`; `pnpm lint:spec` 0 duplicates

## Notes

- Run: `TEST_DATABASE_URL=… cargo test -p oxb_app --test wallet_anvil` (anvil from `ANVIL_BIN`,
  `PATH` or `~/.foundry/bin`, `foundryup`). The suite resets the wallet rows of chain 11155111
  (a fresh chain reuses nonces and hashes): a test database only. ~12 s.
- Bug filed: OXB-6.12. On Anvil's default hardfork (Amsterdam, EIP-8037) the 21000 gas of a native
  transfer runs out of gas when it creates the recipient account: the ERC-20 gas top-up reverted on
  every pass (`debug_traceTransaction`: out of gas). The suite pins `osaka` (Sepolia's fork) until
  the fix; drop the pin to rerun it after OXB-6.12.
- `cargo test --workspace` (Postgres in Docker): every suite passes but four. Plan 6, test drift
  fixed here: `oxb_mod_auth` `router_operations` (11 vs 9) and `oxb_kernel_config`
  `defaults_match_env_example` (dev xpub). Outside plan 6, not filed: `admin_http`
  `me_refresh_sign_out_change_password` expects 12 moderator permissions, the role has 7 since
  the base import; `users_auth_flows` needs a `psql` binary on `PATH` (environment).
- Blocked by OXB-6.12 only: after the fix, drop the `--hardfork osaka` pin and rerun the suite.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → blocked (Dong Nguyen): waiting for OXB-6.12
- 2026-12-09 blocked → done (Dong Nguyen): Anvil suite passes on the default fork (osaka pin dropped); reverting-contract withdrawal now fails at estimate, test updated.
