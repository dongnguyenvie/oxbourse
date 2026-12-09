---
title: Exchange admin
description: Admin console pages for assets, markets, engines, binary, risk, wallets, reconciliation and the market-maker bot.
order: 40
prefixes: [XAD]
covers: 'Staff pages and permissions for assets and networks, markets, halts, binary pool, insurance fund, withdrawal approval, reconciliation, bot control'
---

# Exchange admin

The foundation admin console (`ADM` rules: password + TOTP, RBAC, audit log) gains exchange pages.
Every write is in the audit log.

| ID | Rule |
|---|---|
| XAD-1 | New permissions: `exchange.assets`, `exchange.markets`, `exchange.risk`, `exchange.wallet.approve`, `exchange:ledger_read`, `exchange:ledger_adjust`, `exchange.bot`, `exchange.copy` (CPY-50). Persisted as `PermissionKey` values in the `resource:verb` form: `exchange.assets` (write) is `exchange:assets_write` and `exchange.wallet.approve` is `exchange:wallet_approve`, `exchange:ledger_read` and `exchange:ledger_adjust` are the ledger pair (XAD-33, XAD-34), all granted to the `admin` role only (`moderator` gets none); the other keys are added with their phases. |
| XAD-10 | Dashboard: volume per product, open interest, binary pool P&L, insurance fund, hot wallet balances vs limits, reconciliation status, feed health. |
| XAD-12 | Assets and networks (WAL-2..5, WAL-8): list, add, edit limits and fees, enable/disable deposit, withdraw or the asset. Pages `/admin/assets` (table of assets with their networks and flags, add-asset dialog, enable switch) and `/admin/assets/{code}` (the networks of one asset: add network, edit limits, fee and confirmations, deposit and withdraw switches); needs `exchange:assets_write`, and every write is in the audit log. Turning a flag off asks for confirmation. |
| XAD-20 | Binary symbols: payout, limits, exposure, enable; round browser with prices and settlement status. |
| XAD-23 | Binary staff operations (tag `admin-binary`, `/v1/admin/binary`): `adminBinarySymbols` lists the symbols, `adminBinaryRounds` pages rounds newest first (filter `symbol`, `status`) with prices, totals and settlement status, `adminBinaryPool` returns the pool P&L per symbol and book. Reads need `metrics:read`; `adminUpdateBinarySymbol` needs `exchange:binary_write` (admin role). |
| XAD-24 | `adminUpdateBinarySymbol` edits `payoutRate` (> 0, ≤ 1, 4 decimals), `minStake`, `maxStake`, `maxExposure` (minor units, digits) and `enabled`; fields left out stay. `maxStake` ≥ `minStake` > 0 and `maxExposure` ≥ 0, else `VALIDATION_FAILED`. A change applies to rounds that open later: a round keeps the payout rate copied at open (BIN-18). The edit and its audit row (`binary_symbol_update`, before and after state) commit together; a denied call is audited as `permission_denied` (ADM-6). |
| XAD-25 | Pool P&L (`adminBinaryPool`, book `real` default or `paper`, optional `days` window on `settled_at`, default 30): per symbol the settled stake, the paid out amount (win payout, tie and void refunds) and `pnl` = stake − paid out, from the point of view of the pool (positive = the house gained), plus the stake still open and the totals. |
| XAD-21 | Markets: create spot and perp symbols (assets, tick, lot, fees, leverage, tiers), halt / resume / reduce-only. |
| XAD-22 | Market-maker bot: status, inventory, start/stop (kill switch). |
| XAD-30 | Withdrawals queue: approve / reject above threshold (WAL-21), with member history; approval needs a second staff member when amount > `WITHDRAW_DUAL_THRESHOLD` (four-eyes). |
| XAD-31 | Ledger: member balances and entries (read), reconciliation runs and drift (LED-50), manual `adjustment` entries with reason, four-eyes. |
| XAD-32 | Risk: positions near liquidation, liquidations, funding history, insurance fund flows. |
| XAD-33 | Ledger read and reconciliation (XAD-31): `exchange:ledger_read` reads a member's balances and postings (by member id, real or paper book), the reconciliation runs newest first and the drift rows of one run; `exchange:ledger_adjust` also queues a run now (`trigger = staff`, audit `ledger.reconciliation.run`). A run only records drift (LED-50). Both permissions belong to the `admin` role. |
| XAD-34 | Four-eyes adjustment (XAD-31): a staff member with `exchange:ledger_adjust` requests an adjustment of one member wallet (member, asset, book, wallet type, `credit` raises or `debit` lowers the member's `available`, amount > 0 in minor units, reason 1..500 characters); nothing is posted while it is `pending`. A second staff member with the same permission approves it, which posts one balanced `adjustment` entry between the member's `available` account and the system account `adjustment` (idempotency key `adjustment:<id>`, LED-20; a debit beyond available is `INSUFFICIENT_FUNDS` and the request stays pending), or rejects it with an optional note. The requester can never decide their own request (`FOUR_EYES_REQUIRED`, 403); a decided request answers `ADJUSTMENT_DECIDED` (409). Request, approval and rejection are audit-logged (`ledger.adjustment.request` / `.approve` / `.reject`) with before and after. |

## Parity notes

Exchange admin consoles are not public; parity applies only to the parameters staff edit (symbol
filters, leverage brackets, funding caps, network fees and limits), which use the same names as
the compat API's exchangeInfo.
