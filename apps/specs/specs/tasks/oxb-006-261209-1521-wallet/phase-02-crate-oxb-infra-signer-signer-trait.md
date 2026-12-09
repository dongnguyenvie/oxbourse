---
title: "OXB-6.2 Crate oxb_infra_signer: Signer trait, mock driver, remote driver"
id: OXB-6.2
kind: phase
plan: OXB-6
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-2
blocked_by: [OXB-2.9]
specs: [WAL-30, WAL-31, SEC-5]
created: 2026-12-09
updated: "2026-12-09"
order: 2
started: "2026-12-09"
finished: "2026-12-09"
minutes: 10
---

# OXB-6.2 Crate oxb_infra_signer: Signer trait, mock driver, remote driver

Plan: [OXB-6](./plan)

## Goal

Mock signs with the public test mnemonic only; production refuses the mock.

## Spec

WAL-30, WAL-31, SEC-5; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/infra/signer/` (`Cargo.toml`, `src/lib.rs`, `src/types.rs`,
  `src/tx.rs`, `src/mock.rs`, `src/remote.rs`, `src/contract.rs`)
- Modify: `apps/rust-api/Cargo.toml` (workspace deps `k256`, `sha3`), `apps/rust-api/Cargo.lock`,
  `apps/rust-api/.env.example`, `apps/rust-api/crates/kernel/config/src/{groups,lib,validate}.rs`,
  `apps/rust-api/crates/app/src/testutil.rs` (production fixture), `apps/specs/specs/oxbourse/wallet.md`
  (WAL-30, WAL-31)

## Steps

1. `pnpm gen rust:component signer mock`, `pnpm gen rust:component signer remote`.
2. Trait `Signer { driver, address(KeyRef), sign(&SignRequest) -> SignedTx }`, `KeyRef::{Hot, Deposit(i)}`,
   `Eip1559Tx`, `SignAudit` (WAL-32 fields), chain id guard (31337, 11155111), `ensure_allowed`.
3. EIP-1559 RLP and signing hash; `signed_raw` assembles the raw tx from `(yParity, r, s)` and checks
   low `s` and recovery to the expected address.
4. `mock`: BIP-39 seed of the Anvil mnemonic (aws-lc-rs PBKDF2), BIP-32 (aws-lc-rs HMAC-SHA512, k256),
   hot `m/44'/60'/0'/0/0`, deposit `m/44'/60'/1'/0/i`.
5. `remote`: HMAC-SHA256 signed `POST /v1/address`, `/v1/sign` (reqwest).
6. Config `SIGNER` / `SIGNER_REMOTE_URL` / `SIGNER_REMOTE_SECRET` / `SIGNER_REMOTE_TIMEOUT_MS`;
   production refuses `mock` (WAL-31).

## Acceptance

- [x] `oxb_infra_signer` with the `Signer` trait, `mock` and `remote` drivers behind features
- [x] mock signs only for chain ids 31337 / 11155111; no key or mnemonic is read from config (WAL-30)
- [x] `APP_ENV=production` with `SIGNER=mock` fails at boot naming `SIGNER` (WAL-31)
- [x] every signing request logs its audit fields on target `oxb::signer::audit` (WAL-32)

## Gates

- [x] `pnpm gates:rust`

## Notes

- Not wired into `Deps` / `oxb_app` drivers yet: the first consumer (OXB-6.6 withdrawal signing)
  builds `MockSigner::new()` or `RemoteSigner::new(RemoteOptions { .. })` from `Config.signer`.
- `Address` lives in this crate; OXB-6.1 (chain client) may define its own: unify when both land.
- Vector tests (Anvil account 0 = `0xf39f…2266`, RLP vectors, refusals) are written `#[ignore]` for
  the test ticket OXB-6.11; they were not run here (no tests outside test tickets).
- Shared files touched: workspace `Cargo.toml` / `Cargo.lock` (new deps `k256 =0.13.4`,
  `sha3 =0.10.8`), kernel config, and `crates/app/src/testutil.rs` (its production fixture needs
  `SIGNER=remote` now).

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 10m: oxb_infra_signer: Signer trait (address, sign EIP-1559), mock (Anvil mnemonic, BIP-32, chain ids 31337/11155111) and remote (HMAC-signed HTTP, signature recovered and checked) drivers; SIGNER config, production refuses mock (WAL-31)
