---
title: Ledger
description: Double-entry append-only ledger in Postgres: accounts, postings, holds, idempotency, transfers between products, reconciliation.
order: 31
prefixes: [LED]
covers: 'Ledger accounts, journal entries and postings, balances, holds, idempotency keys, internal transfers, partitioning, reconciliation, property tests'
---

# Ledger

One ledger holds every balance of every product. Crate `crates/modules/ledger` (+ `ledger_port`);
other modules move money only through `ledger_port`. Ideas from cala-ledger (Apache-2.0).

## Model

| ID | Rule |
|---|---|
| LED-1 | An **account** has id, owner (member id or `system:<name>`), asset, book (`real` or `paper`), wallet type (`spot`, `futures`, `binary`, `funding`), sub-balance (`available` or `locked`) and normal side (debit/credit); a member's balances are keyed by (member, asset, wallet type, sub-balance). Assets come from the registry (WAL-2); one asset on several chains is one ledger asset (WAL-3). System accounts: `fees`, `insurance:<asset>`, `binary_pool`, `hot_wallet:<asset>`, `cold_wallet:<asset>`, `deposits_pending`, `withdrawals_pending`, `mm`, and one funds account `copy:<walletId>` per copy wallet (CPY-16; its name is the one that may carry a lowercase UUID, the database check `ledger_accounts_system_name` accepts it besides `^[a-z_]+(:[A-Z0-9]{2,12})?$`). |
| LED-2 | A **journal entry** has id, idempotency key, kind (`deposit`, `withdrawal`, `transfer`, `trade`, `fee`, `binary_stake`, `binary_payout`, `funding`, `liquidation`, `insurance`, `adjustment`, `faucet` (a demo top-up, FCT-11)), reference (order/trade/round id), created_at, and ≥ 2 **postings** (account, amount in minor units, debit or credit). |
| LED-3 | **Conservation**: in every entry, per asset, the sum of debits equals the sum of credits. An entry that does not balance is rejected before write (`LEDGER_UNBALANCED`) and never stored. Checked again by a deferred Postgres constraint trigger at commit, which also rejects an entry with fewer than 2 postings and a posting whose asset is not its account's asset. |
| LED-4 | Append-only: postings and entries are never updated or deleted (no `UPDATE`/`DELETE` grants on those tables for the app role). A `BEFORE UPDATE OR DELETE` / `TRUNCATE` trigger refuses those statements for every role, the owner included (`LEDGER_APPEND_ONLY`). A mistake is fixed by a reversing entry of kind `adjustment` that cites the original (`reverses_entry_id`). |
| LED-5 | An account's balance = Σ credits − Σ debits (credit-normal) of its postings; a cached `balances` row per account is updated in the same transaction with an optimistic version, so balance reads are O(1). |
| LED-6 | Member accounts never go negative: an entry that would make available < 0 is rejected (`INSUFFICIENT_FUNDS`). System accounts may (e.g. `hot_wallet` mirrors chain). |

## Holds

| ID | Rule |
|---|---|
| LED-10 | A **hold** reserves funds for an open order, a binary stake before round lock, or a pending withdrawal: `available = balance − Σ active holds`. Placing a hold is an entry from the member's `available` sub-balance to its `locked` sub-balance (LED-1), so holds also balance (LED-3). |
| LED-11 | A hold is released or captured exactly once, by its id; releasing an unknown or closed hold is a no-op returning the existing result. A `ledger_holds` row (available and locked account, amount, status `open` / `released` / `captured`, placing and closing entry) is locked `FOR UPDATE` while it closes; a release moves locked back to available, a capture moves locked to an account of the same asset the caller names. |
| LED-12 | Account normal side (LED-5): member accounts and system accounts are credit-normal, except `hot_wallet:*` and `cold_wallet:*` (debit-normal, they mirror chain holdings). An account is opened on first use with a zero `ledger_balances` row. LED-6 applies to both sub-balances of a member. Errors: `LEDGER_UNBALANCED` and `INSUFFICIENT_FUNDS` are 422 (`INSUFFICIENT_FUNDS` carries `accountId`). |
| LED-13 | Partial capture (LED-11): an entry may take part of an open hold (`post_capturing`, each part > 0 and at most `amount − captured`, and the entry debits the hold's `locked` account by at least the parts it takes); `ledger_holds.captured` grows by the part in the entry's transaction and the hold stays open with `amount − captured` locked; the part that reaches the amount closes the hold `captured` with that entry. A replayed entry (LED-20) takes nothing. A release or capture of a partly captured hold moves only `amount − captured`. An open hold is found by its reference (one open hold per reference); `locked_holds` (LED-53) compares each `locked` account with Σ `amount − captured` of its open holds. |

## Idempotency and concurrency

| ID | Rule |
|---|---|
| LED-20 | Every write carries an idempotency key, unique per book; a repeat with the same key and same payload returns the first entry; with a different payload → `IDEMPOTENCY_CONFLICT`. Engine events use `<engine>:<shard>:<seq>` as key, so replay never double-posts. |
| LED-21 | Concurrent writes to one account serialise on its `balances` row (`SELECT … FOR UPDATE`). One global lock order holds for every transaction that moves money, so none can deadlock: first the `ledger_holds` rows it changes, in hold-id order, then the `ledger_balances` rows, in account-id order; a transaction takes no hold row after a balance row. A single post locks its accounts in one statement in that order; a hold release or capture locks its hold, then its accounts. A transaction that posts more than one entry (the ledger-writer batch) locks, before its first entry, every open hold it names and then the balance row of every account any of its entries touches, each set in id order; later locks in the batch are rows it already holds. The ledger-writer keeps transactions short: up to 100 events per transaction, so shared rows (a member's balances, the `fees` account) are held briefly. A post looks up its idempotency key again once it holds its balance locks, before the funds check, so a repeat that waited on a concurrent first post replays (LED-20) instead of failing `INSUFFICIENT_FUNDS`. A caller may post several entries of one book at once on its own transaction (`post_many`): the outcome is that of posting each in turn (each checked by LED-3 and LED-6 in order, each key by LED-20), with the balance rows of them all locked once, up front, in this order, and the entries, postings, keys and balances written in a few statements. |
| LED-22 | Idempotency detail (LED-20): keys live in `ledger_idempotency_keys` (primary key book + key, 1–200 characters) with the SHA-256 fingerprint of the payload (kind, reference, reversed entry, postings in canonical order) and the first entry; an entry's accounts are all in one book (else `LEDGER_UNBALANCED`); `IDEMPOTENCY_CONFLICT` is 409; a replayed hold placement returns the first hold. The ledger-writer runs one task per engine event subject `evt.<engine>.<shard>` (EXC-21): an engine decoder turns each event into zero or more operations (an entry whose accounts are given by key, by the `locked` account of the open hold of a reference, whose amount it captures (LED-13), or beside such a hold: another owner and sub-balance in the hold's asset, book and wallet; or the release of what the open hold of a reference has left, a no-op when none is open), keyed `<engine>:<shard>:<seq>` and `:<n>` from the second operation of an event; up to 100 events post in one transaction (locked up front in the LED-21 order) that also moves the subject's cursor in `ledger_writer_cursors`, so a restart resumes after the last committed batch. A refused entry or an undecodable event rolls its batch back and stops the writer with an error log, never skipping the event. |

## Transfers

| ID | Rule |
|---|---|
| LED-30 | `createTransfer { asset, amount, from, to }` moves available funds between the member's own wallets (spot, futures, binary, funding) in one entry. Futures → other wallets is limited to available margin that leaves maintenance margin covered (RSK-12). |
| LED-31 | Member-to-member transfers (by member id or email, off-chain, free) are v2 behind `INTERNAL_TRANSFER_ENABLED`; they are ledger entries only (WAL-0), with an OTP step-up (SEC-9). |
| LED-32 | `listBalances` (`GET /v1/ledger/balances`, tag `ledger`, member session) returns the caller's balances, one item per (asset, book, wallet type) with `available` and `locked` as minor-unit digit strings, from the cached `ledger_balances` rows (LED-5); filters `book` (default `real`), `walletType`, `assetId`; a page `{ data, pageInfo }` on `first` / `after`, ordered by asset id, book, wallet type. |
| LED-33 | `listLedgerEntries` (`GET /v1/ledger/entries`, tag `ledger`, member session) returns the caller's own postings newest first (created_at, id), each with its entry id, kind, reference, wallet type, sub-balance, side and amount (digit string); filters `book` (default `real`), `assetId`, `walletType`, `kind`; a page on `first` / `after` (keyset). Only the caller's accounts are read. |
| LED-34 | `createTransfer` (`POST /v1/ledger/transfers`, tag `ledger`) takes `assetId`, `amount` (minor units, digit string, > 0), `from`, `to` (wallet types, different) and optional `book`, plus the required `Idempotency-Key` header (XAP-2, 1 to 128 printable ASCII characters). It posts one `transfer` entry: debit the member's `available` account of `from`, credit that of `to`; a short source → `INSUFFICIENT_FUNDS` (LED-6). The ledger key is scoped to the member (`transfer:<memberId>:<key>`); a repeat with the same body returns the first entry with `replayed: true`, a different body → `IDEMPOTENCY_CONFLICT` (LED-20). The futures margin limit of LED-30 (RSK-12) is applied by the futures phase that owns margin, not here. |

## Storage and scale

| ID | Rule |
|---|---|
| LED-40 | `ledger_postings` and `ledger_entries` are range-partitioned by month on `created_at`; a posting carries its entry's `created_at`, so both land in the same month; partitions (`<table>_YYYYMM`, UTC months) are created ahead by `ledger_ensure_partitions(months)`, which a scheduled job calls (3 months) and which gives each partition it creates its own `BEFORE TRUNCATE` guard (`<partition>_no_truncate`) at once, so a freshly migrated database refuses TRUNCATE of any partition, and old partitions stay online (no deletion of ledger history). The job is `ledger.partition-maintenance` (schedule id `ledger-partition-maintenance`, cron `17 3 * * *` UTC, no payload, idempotent, retried on failure): it creates the missing partitions, gives every partition still without it its `BEFORE TRUNCATE` guard (`<partition>_no_truncate`, a safety net: a TRUNCATE of one partition does not fire the parent's trigger, LED-4), logs `ledger: partition maintenance ok` with the counts and the newest month, and logs `ledger: partition maintenance failed` at error on failure. |
| LED-41 | Amount columns are `numeric(39,0)` with `CHECK (amount > 0)`; the side is a separate enum column. |
| LED-42 | `pnpm --filter rust-api check:user-data` lists ledger tables: a purged member's ledger rows are kept (legal record), owner id stays, PII lives elsewhere. |

## Reconciliation and tests

| ID | Rule |
|---|---|
| LED-50 | A reconciliation job (hourly, and on demand from the admin console) checks: per asset and book, Σ all postings = 0 net; each cached balance = sum of its postings; Σ member+system balances of an on-chain asset = hot + cold wallet chain balances ± pending; engine positions/orders hold amounts = ledger holds. Drift raises the `oxb_ledger_reconciliation_drift` metric and an admin alert; it never auto-corrects. |
| LED-51 | Property tests (proptest) generate random sequences of deposits, transfers, holds, trades, fees and reversals and assert after each step: LED-3 per entry, Σ balances = 0 per asset, no member balance < 0, available = balance − holds, replay of the same entries with the same keys changes nothing (LED-20). |
| LED-52 | The ledger never uses floats (EXC-10); conversions to display strings live in `packages/core` and `crates/kernel/money` (`oxb_kernel_money`: `Amount`, `Scale`, `Rounding`, `Price`, `to_display` / `from_display`, which refuses more decimals than the scale) money helpers, round-trip tested. |
| LED-53 | Reconciliation run (LED-50): job `ledger.reconcile` (payload `{ runId? }`) runs hourly (schedule `ledger-reconcile-hourly`, `5 * * * *` UTC); a staff request records a `queued` run (`trigger` `staff`, `requested_by` the admin account) and queues the job with its id, so a replayed job finds the run finished and does nothing. A run (`ledger_reconciliation_runs`: `queued` → `running` → `ok` / `drift` / `failed`) reads the ledger in one read-only repeatable-read snapshot and makes the ledger-internal checks: `book_net` (per asset and book, Σ debits = Σ credits), `balance_cache` (each cached balance = its postings on the normal side, LED-5), `locked_holds` (each member `locked` account = Σ its open holds, LED-10). Each mismatch is a `ledger_reconciliation_drifts` row (check, asset, book, account or none, `expected`, `actual`, `drift = actual − expected`). The chain check is added by the wallet (WAL-27) and the engine-holds check by the engines, each as a new check label. Drift publishes `ledger.reconciliationDrifted { runId }` in the run's transaction (the admin alert: the `admin` module listens and mails the `ledger-drift-alert` template, run id and a link to the admin console, to every active staff account whose role grants `exchange:ledger_read`; a failed mail retries the event, so delivery is at least once) and logs an error with `alert=ledger_reconciliation_drift`. Metrics, in the process that ran the job: `oxb_ledger_reconciliation_drift{check,asset,book}` (absolute drift of the last completed run, minor units; reset each completed run, so a balanced series disappears), `oxb_ledger_reconciliation_runs_total{status}`, `oxb_ledger_reconciliation_last_completed_timestamp_seconds`. A failed run (database error) is recorded `failed` with its error, leaves the metric as it was and is not retried: the next hourly run tries again. |

## Parity notes

Matches: wallet types (spot, USDT-M futures, funding) with free / locked balances, transfer types
(`MAIN_UMFUTURE`-style pairs, mapped in the compat API), asset ledger history. Changes: a binary
wallet; every movement is a double-entry journal entry visible to staff. Out of scope: margin
wallet, earn, dust conversion.
