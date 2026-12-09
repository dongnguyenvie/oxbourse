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
| XAD-1 | New permissions: `exchange.assets`, `exchange.markets`, `exchange.risk`, `exchange.wallet.approve`, `exchange.ledger.read`, `exchange.ledger.adjust`, `exchange.bot`, `exchange.copy` (CPY-50). Persisted as `PermissionKey` values in the `resource:verb` form: `exchange.assets` (write) is `exchange:assets_write` and `exchange.wallet.approve` is `exchange:wallet_approve`, both granted to the `admin` role only (`moderator` gets none); the other keys are added with their phases. |
| XAD-10 | Dashboard: volume per product, open interest, binary pool P&L, insurance fund, hot wallet balances vs limits, reconciliation status, feed health. |
| XAD-12 | Assets and networks (WAL-2..5, WAL-8): list, add, edit limits and fees, enable/disable deposit, withdraw or the asset. Pages `/admin/assets` (table of assets with their networks and flags, add-asset dialog, enable switch) and `/admin/assets/{code}` (the networks of one asset: add network, edit limits, fee and confirmations, deposit and withdraw switches); needs `exchange:assets_write`, and every write is in the audit log. Turning a flag off asks for confirmation. |
| XAD-20 | Binary symbols: payout, limits, exposure, enable; round browser with prices and settlement status. |
| XAD-21 | Markets: create spot and perp symbols (assets, tick, lot, fees, leverage, tiers), halt / resume / reduce-only. |
| XAD-22 | Market-maker bot: status, inventory, start/stop (kill switch). |
| XAD-30 | Withdrawals queue: approve / reject above threshold (WAL-21), with member history; approval needs a second staff member when amount > `WITHDRAW_DUAL_THRESHOLD` (four-eyes). |
| XAD-31 | Ledger: member balances and entries (read), reconciliation runs and drift (LED-50), manual `adjustment` entries with reason, four-eyes. |
| XAD-32 | Risk: positions near liquidation, liquidations, funding history, insurance fund flows. |

## Parity notes

Exchange admin consoles are not public; parity applies only to the parameters staff edit (symbol
filters, leverage brackets, funding caps, network fees and limits), which use the same names as
the compat API's exchangeInfo.
