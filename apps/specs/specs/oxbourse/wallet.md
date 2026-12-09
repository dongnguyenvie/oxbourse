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

## Deposits

| ID | Rule |
|---|---|
| WAL-10 | `depositAddress { asset }` returns the member's address, derived on demand from an HD **xpub** (BIP-32/44 path `m/44'/60'/1'/0/<index>`, the deposit key `deposit/<index>` of the signer, WAL-30, so it never equals the hot wallet `m/44'/60'/0'/0/0`), and the asset's networks that take deposits (chain id, `native` / `erc20`, contract, decimals, min deposit, confirmations). `WALLET_DEPOSIT_XPUB` is the Base58Check `xpub` / `tpub` of the node `m/44'/60'/1'/0` (depth 4; a private key, another depth or a bad checksum is refused at boot and deposits stay off); the dev value is the node of the public Anvil test mnemonic, matching the mock signer, and production refuses it. The index is allocated once per member, on the first request, from a sequence (`0 … 2^31 − 1`, non-hardened) and never reused, even when a concurrent request loses it; the member keeps one address for every asset and every EVM network (`wallet_deposit_addresses`, kept like the ledger). Refusals: an unknown asset `NOT_FOUND`; the asset disabled or none of its networks `deposit_enabled` → 422 `DEPOSIT_DISABLED`; no valid xpub, or a stored address that no longer derives from the configured xpub (it was changed under allocated addresses) → 503 `DEPOSIT_UNAVAILABLE`. The API holds only the xpub; it cannot sign. |
| WAL-11 | A chain watcher follows new blocks (polling `eth_getLogs` / blocks, `CHAIN_RPC_URL`), records each transfer to a known address as a `deposit` (`seen`) with tx hash + log index as idempotency key, and credits the member through the ledger after `confirmations` blocks (default 12). |
| WAL-12 | Reorgs: the watcher keeps the last 64 block hashes; a deposit whose block leaves the canonical chain before crediting goes back to `seen`/`dropped`; after crediting, a reorg raises an admin alert and an `adjustment` is a staff action, never automatic. |
| WAL-13 | Deposits below the asset's minimum are recorded but not credited (`below_minimum`). |

## Withdrawals

| ID | Rule |
|---|---|
| WAL-20 | `createWithdrawal { asset, chainId, amount, address, idempotencyKey }` (amount in minor units, EXC-12) checks the address (EIP-55: `0x` + 40 hex digits, a mixed-case address must carry a valid checksum, a single-case one is accepted and stored checksummed, the zero address is refused → `INVALID_ADDRESS`), the asset and network enabled (`WITHDRAW_DISABLED`), the exact conversion to the token's decimals (`AMOUNT_PRECISION`, WAL-3), the network's min/max (`AMOUNT_OUT_OF_RANGE`), the whitelist (WAL-29) and the daily limit (WAL-28), then holds amount + the network's `withdraw_fee` on the member's real `funding` wallet (LED-10, entry kind `withdrawal`, `INSUFFICIENT_FUNDS` when short). Requires a fresh email OTP step-up (SEC-9, `STEP_UP_REQUIRED`). A repeat of an idempotency key returns the first withdrawal without a new check; the same key with another asset, chain, address or amount → `IDEMPOTENCY_CONFLICT` (WAL-25). Members read their own withdrawals newest first (`myWithdrawals`). |
| WAL-21 | States: `requested → approved → signing → broadcast → confirmed` or `rejected` / `failed` (hold released). A request at or above the asset's `withdraw_review_threshold` (WAL-28), or with a risk flag (WAL-26), stays `requested` until staff approve it (`adminApproveWithdrawal`) or reject it with a reason (`adminRejectWithdrawal`, XAD-30); at or above `withdraw_dual_threshold` two different staff members approve (four-eyes, the first approval is recorded and the same approver again → `SECOND_APPROVER_REQUIRED`); any other request is `approved` at once. Only `requested` is rejected; only `approved`, `signing` and `broadcast` fail; nothing leaves `confirmed`, `rejected` or `failed`, and an action on a withdrawal in another state → `WITHDRAWAL_NOT_PENDING`. Each staff action is audited. |
| WAL-22 | Withdrawals are built by the wallet service and signed through the `Signer` trait (`sign_tx(chain_id, unsigned_tx) -> signed_tx`); nonce management is per hot wallet, serialised. |
| WAL-24 | **Sweeps**: a job moves credited deposits from per-member deposit addresses to the hot wallet once an address holds ≥ `SWEEP_MIN` of an asset. For an ERC-20 the job first tops up the address with gas (ETH from the hot wallet) and sweeps after the top-up confirms; gas is posted to the `fees` system account as an expense entry. Sweeps are signed through the `Signer` (WAL-30) and change no member balance. |
| WAL-25 | Withdrawal idempotency: one withdrawal per `idempotencyKey` per member (LED-20), and the signed transaction hash is stored before broadcast; a retry rebroadcasts the same signed transaction, never signs a second one. Nonces are allocated per hot wallet and chain from one serialised allocator, and a stuck transaction is replaced (same nonce, higher fee) only by a staff action. |
| WAL-26 | Withdrawal checks before approval: address whitelist when the member turned it on (WAL-29), daily limit per asset (WAL-28), risk flags, and the network's `withdraw_enabled`. Risk flags send the request to staff review (WAL-21): `NEW_ACCOUNT` (account younger than 7 days), `SECURITY_CHANGE` (the whitelist turned on or off, or an address added or removed, in the last 24 h; members sign in by OTP and have no password or 2FA to change) and `UNTRADED_DEPOSIT` (a credited deposit of the asset not traded since, computed once deposits (WAL-11) and the trading engines exist). A failed or rejected withdrawal releases its hold (LED-11). |
| WAL-27 | Reconciliation (LED-50): per asset, Σ ledger liabilities (member balances + pending withdrawals) vs on-chain hot + cold + unswept deposit-address balances; a mismatch above `RECON_TOLERANCE` alerts staff. |
| WAL-28 | Withdrawal limits per asset on the `assets` registry row, in ledger minor units, null = none, edited by staff (XAD-12): `withdraw_daily_limit` (Σ amount of the member's withdrawals of the asset created since 00:00 UTC, not `rejected` or `failed`, plus the new amount; above it → `WITHDRAW_LIMIT_EXCEEDED`), `withdraw_review_threshold` and `withdraw_dual_threshold` (WAL-21). The network's `min_withdraw`, `max_withdraw` and `withdraw_fee` are minor units of the asset too. A member's requests and whitelist changes run one at a time (a lock on the member's settings row), so concurrent requests cannot pass the daily limit together. |
| WAL-29 | Address whitelist: `withdrawAddresses` lists the member's setting and addresses; `setWithdrawWhitelist { enabled }`, `addWithdrawAddress { chainId, address, label? }` (EIP-55 as WAL-20, a chain of the registry, label ≤ 64 characters, at most 50 addresses, a duplicate → `ADDRESS_EXISTS`, the 51st → `WHITELIST_FULL`) and `removeWithdrawAddress` each need a fresh step-up (SEC-9). A new address is usable 24 h after it was added; while the whitelist is on, a withdrawal to an address that is not on it or not usable yet → `ADDRESS_NOT_WHITELISTED`. |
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
