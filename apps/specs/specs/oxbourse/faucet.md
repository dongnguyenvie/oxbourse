---
title: Demo faucet
description: Testnet demo top-ups of the real book from a system faucet account, behind a deploy flag and a staff pause switch, with limits, and no on-chain withdrawal once it issued money.
order: 33
prefixes: [FCT]
covers: 'DEMO_FAUCET_ENABLED flag and its production refusal, faucetStatus, createFaucetTopup with caps and rate limit, system:faucet ledger account and faucet entries, withdrawals refused in demo and after any grant, chain reconciliation, adminGrantFaucet, adminGetFaucetStats, adminSetFaucetPaused'
---

# Demo faucet

Phase: 🔵 Post-MVP (OXB-11).

A testnet demo deploy lets members top up their **real** book (LED-1) funding wallet from a
system account, so the trading screens can be tried without a Sepolia deposit. It is not the
paper book's faucet (PAP-1): faucet money sits on the real book next to deposited money, so the
deploy refuses every on-chain withdrawal while the flag is on, and for good once any grant was
made (FCT-12). Crate
`crates/modules/faucet` (`oxb_mod_faucet`, tag `faucet`, staff tag `admin-faucet`); it posts
through the ledger only (ENG-583).

## Flag and configuration

| ID | Rule |
|---|---|
| FCT-1 | `DEMO_FAUCET_ENABLED` (default `false` in `apps/rust-api/.env.example` and in code) turns the faucet on for the whole deploy. Off, `createFaucetTopup` and `adminGrantFaucet` answer 403 `FAUCET_DISABLED` and `faucetStatus` says `enabled: false`; the stats stay readable. The flag changes only with a restart; the staff pause (FCT-4) is the switch without one. |
| FCT-2 | Boot refusal (the pattern of WAL-31, `kernel/config`): `DEMO_FAUCET_ENABLED=true` with `APP_ENV=production` fails at startup, so a production deploy never issues faucet money. |
| FCT-3 | `FAUCET_LIMITS` sets, per asset code, the cap of one top-up and the cap per member per UTC day, in ledger minor units of the asset (EXC-12): `CODE=perRequest/perDay` items separated by commas, each cap a positive integer and `perRequest ≤ perDay`; default `USDT=10000000000/50000000000,ETH=1000000000000000000/5000000000000000000` (10 000 USDT / 50 000 USDT, 1 ETH / 5 ETH). A malformed value fails at startup. Only an asset listed there **and** enabled in the registry (WAL-2) can be topped up. The member rate limit is the core constants `FAUCET_RATE_LIMIT` (10 top-ups) per `FAUCET_RATE_WINDOW_S` (3600 s) per member, fixed window (`packages/core`, copied in Rust and compared by `check:enums`). |
| FCT-4 | **Pause switch**: one `faucet_settings` row (`paused`, who and when) that staff flip with `adminSetFaucetPaused` (FCT-22), read on every request, so it acts without a restart. Paused, `createFaucetTopup` answers 403 `FAUCET_PAUSED`; staff grants (FCT-20) still work. |
| FCT-5 | `faucetStatus` (`GET /v1/faucet`, tag `faucet`, no session needed) returns `{ enabled, paused, assets }`: `assets` lists, when enabled, each asset that can be topped up (FCT-3) as `{ asset, assetId, perRequestMax, dailyMax }` (caps as digit strings), ordered by code; empty when off. The web shows the top-up and the demo banner only when `enabled` is true. |
| FCT-6 | `getFaucetAllowance` (`GET /v1/faucet/allowance`, tag `faucet`, member session) returns `{ assets }`: for each asset of `faucetStatus`, `{ asset, assetId, leftToday }`, its daily cap less the member's own top-ups since 00:00 UTC (never below zero, a digit string); empty when the faucet is off. |

## Member top-up

| ID | Rule |
|---|---|
| FCT-10 | `createFaucetTopup` (`POST /v1/faucet/topups`, tag `faucet`, member session) takes `{ asset, amount }` (`asset` the code such as `USDT`, `amount` minor units as digits, > 0) and the required `Idempotency-Key` header (XAP-2, 1 to 128 printable ASCII characters). Checks in order: flag on (`FAUCET_DISABLED`), not paused (`FAUCET_PAUSED`), a repeat of the member's key returns the first grant (`replayed: true`; another asset or amount → 409 `IDEMPOTENCY_CONFLICT`), the asset can be topped up (FCT-3, else 422 `FAUCET_ASSET_UNAVAILABLE`), the rate limit (429 `RATE_LIMITED` with `retryAfterSeconds`), `amount ≤ perRequest` and the member's top-ups of the asset since 00:00 UTC + `amount ≤ perDay` (else 422 `FAUCET_LIMIT_EXCEEDED` with `limitType`, `perRequest` or `daily`, the first cap passed; `limit`, that cap; and `remaining`, what the daily cap still allows today, both digit strings; a staff grant, FCT-20, has no daily cap and its `remaining` is the per-request cap). A member's top-ups run one at a time (a transaction lock per member), so two concurrent requests cannot pass the daily cap together. Answers 201 `{ grant, replayed }`, the grant `{ id, asset, assetId, amount, source, entryId, createdAt }`. |
| FCT-11 | **Ledger**: a grant is one balanced entry (LED-3) of kind `faucet` (LED-2), reference `faucet:<grantId>`, idempotency key `faucet:<grantId>` (LED-20), posted in the same transaction as its `faucet_grants` row: debit the system account `system:faucet` (owner `faucet`, the asset, real book, `funding`, `available`), credit the member's real `funding` `available` account. Nothing credits a member from the faucet without both rows (never a silent mint). `system:faucet` is credit-normal (LED-12) and may go negative (LED-6): its balance is minus the total issued. Member ledger history (`listLedgerEntries`, LED-33) shows these postings with kind `faucet` and filters on it. |
| FCT-12 | **Withdrawals in demo**: `createWithdrawal` (WAL-20) refuses every request first, before any other check, with 403 `WITHDRAWALS_DISABLED_DEMO`, while `DEMO_FAUCET_ENABLED` is true **or any `faucet_grants` row exists** (a member top-up or a staff grant, FCT-24). So once a deploy issued faucet money it never withdraws again, also after the flag is off: faucet money is fungible once traded, so it cannot be told apart from deposited money. An operator who wants real withdrawals starts from a fresh database. With the flag off and grants present, the API logs a warning at boot that says so. A withdrawal requested before the first grant is processed as usual. Deposits, internal transfers and trading are unchanged. |
| FCT-13 | **Chain reconciliation**: faucet money is not an on-chain liability. The liabilities of WAL-35 sum the cached balances of the real book's credit-normal accounts, `system:faucet` included; its negative balance (FCT-11) cancels the faucet credits held by members, so faucet issuance adds nothing to liabilities and raises no false drift (WAL-27). The ledger reconciliation (LED-50) still sees every faucet entry balance to zero. |

## Staff

| ID | Rule |
|---|---|
| FCT-20 | `adminGrantFaucet` (`POST /v1/admin/faucet/grants`, tag `admin-faucet`, permission `exchange:faucet_grant`) takes `{ memberId, asset, amount }` and the required `Idempotency-Key` header (a repeat by the same staff member returns the first grant, another payload → `IDEMPOTENCY_CONFLICT`). It needs the flag on (`FAUCET_DISABLED`) but not unpaused; the asset as FCT-3 (`FAUCET_ASSET_UNAVAILABLE`); an unknown member → 404 `NOT_FOUND`; `amount ≤ perRequest` of the asset (`FAUCET_LIMIT_EXCEEDED`), and no daily cap. It posts like FCT-11 with source `STAFF` and the staff id, is not counted in the member's daily cap, and writes the audit row `faucet.grant` (entity `faucet_grant`, the member as target, after state: member, asset, amount, entry id). Answers 201 `{ grant, replayed }`. |
| FCT-21 | `adminGetFaucetStats` (`GET /v1/admin/faucet/stats`, tag `admin-faucet`, permission `exchange:faucet_grant`) returns `{ stats }`, `stats` being `{ enabled, paused, pausedBy, pausedAt, assets }`: `assets` has one item per asset with grants or a cap, `{ asset, assetId, issued, memberIssued, staffIssued, grants, perRequestMax, dailyMax }` (amounts as digit strings; the caps null for an asset not in `FAUCET_LIMITS`), from the `faucet_grants` rows, ordered by code. |
| FCT-22 | `adminSetFaucetPaused` (`PUT /v1/admin/faucet/paused`, tag `admin-faucet`, permission `exchange:faucet_grant`) takes `{ paused }`, writes the setting (FCT-4) with the staff id and time, and the audit row `faucet.pause` or `faucet.resume` (entity `faucet_settings`, before and after state) when the value changes; setting the current value again changes nothing. Returns what `adminGetFaucetStats` returns. |
| FCT-23 | Permission `exchange:faucet_grant` (`PermissionKey.EXCHANGE_FAUCET_GRANT`, XAD-1) is granted to the `admin` role only (`packages/core` `ROLE_PERMISSIONS`, mirrored in the admin port table). Grant sources are the core enum `FaucetGrantSource` (`MEMBER`, `STAFF`). |
| FCT-24 | `faucet_grants` (id, member `user_id`, asset id, amount `numeric(39,0)` > 0, source, staff id, idempotency key, ledger entry id, created at; one row per member key for `MEMBER`, per staff key for `STAFF`) is listed in the user-data registry (ENG-129): a purged member's grants are kept with the ledger they mirror (LED-42). |
| FCT-25 | **Web**: the member app reads `faucetStatus` once per page load (a failed read leaves the demo UI hidden). When `enabled`, every member page shows a demo banner and the wallet screen a **Top up (demo)** dialog (asset from `assets`, an amount in decimal text parsed at the asset's scale without `Number`, one `Idempotency-Key` per form, caps shown from `perRequestMax` and `dailyMax`, a **Left today** row from `getFaucetAllowance` (FCT-6), a **Max** button that fills the smaller of the per-request cap and what is left today, and an amount above either refused before it is sent, saying which), disabled while `paused`; the **Withdraw** button is disabled with a note (FCT-12). The admin page `/admin/faucet` (nav entry and screen gated on `PermissionKey.EXCHANGE_FAUCET_GRANT`) shows the flag read only, the pause switch (FCT-22), the per-asset totals (FCT-21) and a grant form (FCT-20, member id, asset, amount). The codes `FAUCET_*`, `RATE_LIMITED`, `IDEMPOTENCY_CONFLICT` and `WITHDRAWALS_DISABLED_DEMO` have EN and VI copy; the admin ledger filter labels kind `faucet`. |
