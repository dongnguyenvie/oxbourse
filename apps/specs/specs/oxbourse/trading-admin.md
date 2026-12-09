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
| XAD-21 | Markets: create spot and perp symbols (assets, tick, lot, fees, leverage, tiers), halt / resume / reduce-only. |
| XAD-22 | Market-maker bot: status, inventory, start/stop (kill switch). |
| XAD-30 | Withdrawals queue (`adminWithdrawals`, filter by state, oldest first): approve / reject above threshold (WAL-21), with member history; approval needs a second staff member when amount ≥ the asset's `withdraw_dual_threshold` (four-eyes, WAL-28). Permission `exchange.wallet.approve` (XAD-1); until that key exists the operations need `admin:write`. |
| XAD-31 | Ledger: member balances and entries (read), reconciliation runs and drift (LED-50), manual `adjustment` entries with reason, four-eyes. |
| XAD-32 | Risk: positions near liquidation, liquidations, funding history, insurance fund flows. |

## Parity notes

Exchange admin consoles are not public; parity applies only to the parameters staff edit (symbol
filters, leverage brackets, funding caps, network fees and limits), which use the same names as
the compat API's exchangeInfo.
