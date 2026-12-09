---
title: Wallet
description: On-chain deposits and withdrawals on EVM Sepolia, HD deposit addresses, confirmations, hot/cold split, signer interface.
order: 32
prefixes: [WAL]
covers: 'Deposit addresses (HD), chain watcher, confirmations, withdrawals, limits, hot/cold wallet, signer trait and mock, Sepolia only'
---

# Wallet

Crates `crates/modules/wallet`, `crates/infra/chain` (EVM RPC client), `crates/infra/signer` (trait + mock).

## Custody model

| ID | Rule |
|---|---|
| WAL-0 | **Off-chain trading, on-chain only at the edges.** Trading, fees, funding, liquidation, binary stakes and payouts, and internal transfers (between a member's wallets, and member-to-member when enabled, LED-31) are ledger entries in Postgres only, never chain transactions. The chain is touched only by: deposits (WAL-10..13), withdrawals (WAL-20..22), sweeps from deposit addresses to the hot wallet (WAL-24) and hot↔cold rebalancing (WAL-23). |

## Network

| ID | Rule |
|---|---|
| WAL-1 | The only chain in v1 is EVM **Sepolia** (chain id 11155111): native ETH and one ERC-20 test USDT whose contract address is config. Code refuses to start with any other chain id unless `WALLET_ALLOW_MAINNET=true` **and** a build feature `mainnet` that the repo never enables by default. |
| WAL-2 | **Asset registry**: an `assets` table holds the currency (`code` such as `USDT`, `ETH`, display name, ledger `scale`, `enabled`), and an `asset_networks` table holds each deployment of it: `chain_id`, `kind` (`native` or `erc20`), contract address (null for native), token `decimals`, min deposit, min / max withdraw, withdraw fee, confirmations, `deposit_enabled`, `withdraw_enabled`. |
| WAL-3 | One asset on several chains is **one ledger asset** (USDT on Sepolia and later Tron share the member's USDT balance). Chain amounts convert to the asset's ledger `scale` with one rule: `ledger = chain × 10^(scale − decimals)`, and a chain amount that does not convert exactly (decimals > scale) is truncated for deposits and refused for withdrawals (`AMOUNT_PRECISION`). Ledger `scale` per asset is fixed at creation and never changes. |
| WAL-4 | Staff add an asset or a network, and enable / disable deposits, withdrawals or the asset, from the admin console (XAD-12) without a code change or redeploy; services read the registry through a cache invalidated by an `assets.changed` event. A disabled network stops its watcher and refuses new withdrawals; pending ones finish. |
| WAL-5 | Markets reference assets: spot symbols have base and quote assets, binary and perp symbols a settle asset (perps settle in USDT, FUT-1). A market cannot be enabled while one of its assets is disabled. |
| WAL-6 | Seed (dev and demo): asset `ETH` (scale 18, native on Sepolia), `USDT` and `USDC` (scale 6, each a test ERC-20 on Sepolia whose address is config), `BTC` (scale 8, no network: trading-only in paper mode and for the index). |
| WAL-7 | **Registry reads**: `listAssets` (`GET /v1/assets`) returns the enabled assets with their networks and `getAsset` (`GET /v1/assets/{code}`) one of them; a disabled or unknown code is `NOT_FOUND`. Other modules read the registry, disabled assets included, through `assets_port` (`AssetsReader`). The module caches the whole registry (5 minutes) and drops it on `assets.changed` (WAL-4; payload `{ id }`, idempotent listener, at-least-once delivery). The seed migration adds the four assets of WAL-6 and the native ETH network on Sepolia; the USDT and USDC networks need the config contract address and are added by staff (WAL-4) or the dev seed. |
| WAL-8 | **Staff writes** (XAD-12), all behind `exchange:assets_write` and audited (`asset.create`, `asset.update`, `asset_network.create`, `asset_network.update`, with before and after) and each publishing `assets.changed` in its transaction: `adminAssets` (`GET /v1/admin/assets`, every asset enabled or not, read from the database), `adminCreateAsset` (`POST`, code `^[A-Z0-9]{2,12}$`, name, `scale` 0..36; created enabled, no networks), `adminUpdateAsset` (`PATCH /v1/admin/assets/{assetId}`: name, `enabled`), `adminCreateAssetNetwork` (`POST /v1/admin/assets/{assetId}/networks`: chain id, kind, contract address, decimals, min deposit, min / max withdraw, withdraw fee, confirmations; created with deposits and withdrawals **off**) and `adminUpdateAssetNetwork` (`PATCH .../networks/{networkId}`: min deposit, min / max withdraw (null removes the cap), withdraw fee, confirmations, `depositEnabled`, `withdrawEnabled`). Scale, chain, kind, contract address and decimals never change after creation (WAL-3); a duplicate code, an asset already on the chain or a contract already registered on the chain is 422; amounts are decimal strings in the chain's smallest unit, `maxWithdraw` ≥ `minWithdraw`. |

## Deposits

| ID | Rule |
|---|---|
| WAL-10 | `depositAddress { asset }` returns the member's address, derived on demand from an HD **xpub** (BIP-32/44 path `m/44'/60'/0'/0/<index>`, index allocated once per member and never reused). The API holds only the xpub; it cannot sign. |
| WAL-11 | A chain watcher follows new blocks (polling `eth_getLogs` / blocks, `CHAIN_RPC_URL`), records each transfer to a known address as a `deposit` (`seen`) with tx hash + log index as idempotency key, and credits the member through the ledger after `confirmations` blocks (default 12). |
| WAL-12 | Reorgs: the watcher keeps the last 64 block hashes; a deposit whose block leaves the canonical chain before crediting goes back to `seen`/`dropped`; after crediting, a reorg raises an admin alert and an `adjustment` is a staff action, never automatic. |
| WAL-13 | Deposits below the asset's minimum are recorded but not credited (`below_minimum`). |

## Withdrawals

| ID | Rule |
|---|---|
| WAL-20 | `createWithdrawal { asset, amount, address, idempotencyKey }` checks the address (EIP-55 checksum), min/max, a daily limit per member, and holds amount + fee (LED-10). Requires a fresh email OTP step-up. |
| WAL-21 | States: `requested → approved → signing → broadcast → confirmed` or `rejected` / `failed` (hold released). Above `WITHDRAW_REVIEW_THRESHOLD` a staff approval is required (XAD). |
| WAL-22 | Withdrawals are built by the wallet service and signed through the `Signer` trait (`sign_tx(chain_id, unsigned_tx) -> signed_tx`); nonce management is per hot wallet, serialised. |
| WAL-24 | **Sweeps**: a job moves credited deposits from per-member deposit addresses to the hot wallet once an address holds ≥ `SWEEP_MIN` of an asset. For an ERC-20 the job first tops up the address with gas (ETH from the hot wallet) and sweeps after the top-up confirms; gas is posted to the `fees` system account as an expense entry. Sweeps are signed through the `Signer` (WAL-30) and change no member balance. |
| WAL-25 | Withdrawal idempotency: one withdrawal per `idempotencyKey` per member (LED-20), and the signed transaction hash is stored before broadcast; a retry rebroadcasts the same signed transaction, never signs a second one. Nonces are allocated per hot wallet and chain from one serialised allocator, and a stuck transaction is replaced (same nonce, higher fee) only by a staff action. |
| WAL-26 | Withdrawal checks before approval: address whitelist when the member turned it on (new addresses usable after 24 h), daily limit per asset, risk flags (account age, recent password/2FA change, deposit not yet traded), and the network's `withdraw_enabled`. A failed or rejected withdrawal releases its hold (LED-11). |
| WAL-27 | Reconciliation (LED-50): per asset, Σ ledger liabilities (member balances + pending withdrawals) vs on-chain hot + cold + unswept deposit-address balances; a mismatch above `RECON_TOLERANCE` alerts staff. |
| WAL-23 | Hot/cold split: the hot wallet holds at most `HOT_WALLET_MAX` per asset; above it an alert asks staff to sweep to cold (an address only, never a key in the system). Refills from cold are manual. |

## Signer

| ID | Rule |
|---|---|
| WAL-30 | `Signer` is a trait in `crates/infra/signer` (`oxb_infra_signer`): `address(key)` and `sign(request)` of an EIP-1559 transaction, where `key` is `hot` (the hot wallet) or `deposit/<i>` (deposit address `i`) and the request carries the audit fields of WAL-32; it returns the signed raw transaction and its hash. Drivers, chosen by `SIGNER`: `mock` (in repo, deterministic keys from the public Anvil test mnemonic, hot = `m/44'/60'/0'/0/0`, deposit `i` = `m/44'/60'/1'/0/i`) and `remote` (HTTP to an external signer or KMS at `SIGNER_REMOTE_URL`: `POST /v1/address`, `POST /v1/sign` answering `{ yParity, r, s }`, each request signed with HMAC-SHA256 of `<timestamp>.<body>` under `SIGNER_REMOTE_SECRET`, mTLS in front when wanted); the remote driver assembles the transaction itself and refuses a signature that does not recover to the key's address or has a high `s`. Both drivers refuse chain ids other than 31337 (Anvil) and 11155111 (Sepolia). No driver reads a private key or mnemonic from the repo, env file or database. |
| WAL-31 | Production config with `SIGNER=mock` (the default) fails at startup (`APP_ENV=production`, `kernel/config`); `SIGNER=remote` without `SIGNER_REMOTE_URL` or `SIGNER_REMOTE_SECRET` fails in every environment. |
| WAL-32 | Every signing request is logged (audit, without key material) with withdrawal id, amount, destination and the staff approval if any. |

## Parity notes

Matches: one asset with several **networks** (WAL-2), per-network min/fee/confirmations table,
deposit address per asset and network, withdraw address whitelist (WAL-26), internal transfer
between spot and futures wallets (LED-30), deposit/withdraw history. Changes: Sepolia only (WAL-1),
signer outside the system (WAL-30), no memo/tag networks. Out of scope: travel rule, fiat,
convert, Pay, sub-account transfers.
