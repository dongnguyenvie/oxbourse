---
title: OXB-6.3 HD deposit addresses from xpub
id: OXB-6.3
kind: phase
plan: OXB-6
status: done
area: rust
model: opus
brainstorm: no
priority: P1
owner: Dong Nguyen
branch: task/oxb-6-3
blocked_by: [OXB-3.2]
specs: [WAL-10]
created: 2026-12-09
updated: "2026-12-09"
order: 3
started: "2026-12-09"
finished: "2026-12-09"
minutes: 16
---

# OXB-6.3 HD deposit addresses from xpub

Plan: [OXB-6](./plan)

## Goal

depositAddress allocates indexes once per member.

## Spec

WAL-10; rules not yet specified are written into the spec in the same commit (ENG-531).

## Files owned

<!-- Only these change. Shared wiring: per-owner files (one registration file per module) rather than
     one list two phases append to; a shared root file (package.json scripts, lockfile) names its owner. -->

- Create: `apps/rust-api/crates/modules/wallet/src/{domain/hd.rs,domain/deposit.rs,app/deposit_address.rs,infra/deposits.rs,http/deposit_address.rs}`,
  `apps/rust-api/migrations/20261209181600_wallet_deposit_addresses.sql`
- Modify: `apps/rust-api/crates/modules/wallet/{Cargo.toml,src/lib.rs,src/app/mod.rs,src/domain/mod.rs,src/domain/errors.rs,src/infra/mod.rs,src/http/mod.rs}`,
  `apps/rust-api/crates/kernel/config/src/{groups.rs,validate.rs}`, `apps/rust-api/.env.example`,
  `apps/rust-api/crates/kernel/core/src/codes.rs`, `packages/core/src/constants/error-code.constant.ts`,
  `apps/rust-api/crates/modules/users/src/domain/registry.rs`, `apps/rust-api/Cargo.lock`,
  `apps/specs/specs/oxbourse/wallet.md`

## Steps

1. `pnpm gen rust:operation wallet depositAddress get /wallet/deposit-address`;
   `pnpm gen rust:migration wallet deposit_addresses` (renamed to `20261209181600`, after 6.5's
   `181500`).
2. Migration: `wallet_deposit_index_seq` (0 … 2^31 − 1, no cycle) and `wallet_deposit_addresses`
   (one row per member, unique index and unique lower(address)).
3. Domain: `DepositKeys` parses a Base58Check xpub / tpub of depth 4 (`m/44'/60'/1'/0`) and derives
   child `i` (BIP-32 CKDpub, k256) to its EIP-55 address.
4. Use case: `depositAddress { asset }` returns the asset's deposit networks and the member's
   address, allocating the index once (`ON CONFLICT (user_id) DO NOTHING`, the loser's index stays
   unused), and refuses a stored address the configured xpub no longer derives.
5. Config `WALLET_DEPOSIT_XPUB` (signer group; dev value = Anvil test mnemonic node, matching the
   mock signer; production refuses it); error codes `DEPOSIT_DISABLED`, `DEPOSIT_UNAVAILABLE`;
   user-data registry entry; WAL-10 spec text.

## Acceptance

- [x] `depositAddress` allocates an index once per member and returns the same address after; an
      index is never reused (WAL-10).
- [x] The address derives from the xpub only (no private key in the API); the dev xpub matches the
      mock signer's `deposit/<i>` keys (WAL-10, WAL-30).
- [x] Unknown asset 404, disabled asset / no deposit network `DEPOSIT_DISABLED`, no or changed xpub
      `DEPOSIT_UNAVAILABLE`.
- [x] OpenAPI lists `depositAddress`; `check:schema-names`, `check:user-data`, `check:migrations`
      pass.

## Gates

- [x] `pnpm gates:rust` (after merging `plan/oxb-6`).

## Notes

- WAL-10 said `m/44'/60'/0'/0/<index>`, which collides with the hot wallet path of WAL-30
  (`m/44'/60'/0'/0/0`); the deposit node is now `m/44'/60'/1'/0`, the mock signer's
  `KeyRef::Deposit(i)` path.
- `WALLET_DEPOSIT_XPUB` sits in the existing `Signer` config group (one field), not a new group.
- For OXB-6.4: watcher lookups go by `lower(address)` on `wallet_deposit_addresses`
  (unique index); one address serves every asset and EVM network, so a deposit's asset comes from
  the transfer (native or the token contract), not the address. Add the lookup method to
  `DepositRepository` (`app/deposit_address.rs`) or a watcher trait of its own.
- For OXB-6.7: sweep key = `KeyRef::Deposit(derivation_index)`.
- For OXB-6.9: `GET /v1/wallet/deposit-address?asset=USDT` → `{ asset, address, networks[] }`.

## Log

- 2026-12-09 todo → in-progress (Dong Nguyen)
- 2026-12-09 in-progress → done (Dong Nguyen) in 16m: depositAddress (GET /v1/wallet/deposit-address): BIP-32 CKDpub from WALLET_DEPOSIT_XPUB (node m/44'/60'/1'/0, matches mock signer deposit/<i>), index allocated once per member from a sequence, wallet_deposit_addresses, DEPOSIT_DISABLED/DEPOSIT_UNAVAILABLE, WAL-10 spec
