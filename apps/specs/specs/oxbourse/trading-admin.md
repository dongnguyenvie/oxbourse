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
| XAD-1 | New permissions: `exchange.assets`, `exchange.markets`, `exchange.risk`, `exchange.wallet.approve`, `exchange.ledger.read`, `exchange.ledger.adjust`, `exchange.bot`, `exchange.copy` (CPY-50). |
| XAD-10 | Dashboard: volume per product, open interest, binary pool P&L, insurance fund, hot wallet balances vs limits, reconciliation status, feed health. |
| XAD-12 | Assets and networks (WAL-2..5): list, add, edit limits and fees, enable/disable deposit, withdraw or the asset. |
| XAD-20 | Binary symbols: payout, limits, exposure, enable; round browser with prices and settlement status. |
| XAD-23 | Binary staff operations (tag `admin-binary`, `/v1/admin/binary`): `adminBinarySymbols` lists the symbols, `adminBinaryRounds` pages rounds newest first (filter `symbol`, `status`) with prices, totals and settlement status, `adminBinaryPool` returns the pool P&L per symbol and book. Reads need `metrics:read`; `adminUpdateBinarySymbol` needs `exchange:binary_write` (admin role). |
| XAD-24 | `adminUpdateBinarySymbol` edits `payoutRate` (> 0, ≤ 1, 4 decimals), `minStake`, `maxStake`, `maxExposure` (minor units, digits) and `enabled`; fields left out stay. `maxStake` ≥ `minStake` > 0 and `maxExposure` ≥ 0, else `VALIDATION_FAILED`. A change applies to rounds that open later: a round keeps the payout rate copied at open (BIN-18). The edit and its audit row (`binary_symbol_update`, before and after state) commit together; a denied call is audited as `permission_denied` (ADM-6). |
| XAD-25 | Pool P&L (`adminBinaryPool`, book `real` default or `paper`, optional `days` window on `settled_at`, default 30): per symbol the settled stake, the paid out amount (win payout, tie and void refunds) and `pnl` = stake − paid out, from the point of view of the pool (positive = the house gained), plus the stake still open and the totals. |
| XAD-21 | Markets: create spot and perp symbols (assets, tick, lot, fees, leverage, tiers), halt / resume / reduce-only. |
| XAD-22 | Market-maker bot: status, inventory, start/stop (kill switch). |
| XAD-30 | Withdrawals queue: approve / reject above threshold (WAL-21), with member history; approval needs a second staff member when amount > `WITHDRAW_DUAL_THRESHOLD` (four-eyes). |
| XAD-31 | Ledger: member balances and entries (read), reconciliation runs and drift (LED-50), manual `adjustment` entries with reason, four-eyes. |
| XAD-32 | Risk: positions near liquidation, liquidations, funding history, insurance fund flows. |

## Parity notes

Exchange admin consoles are not public; parity applies only to the parameters staff edit (symbol
filters, leverage brackets, funding caps, network fees and limits), which use the same names as
the compat API's exchangeInfo.
