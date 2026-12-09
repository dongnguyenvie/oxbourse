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
| XAD-1 | New permissions: `exchange.assets`, `exchange:markets_write` (admin role, spot markets), `exchange.risk`, `exchange.wallet.approve`, `exchange.ledger.read`, `exchange.ledger.adjust`, `exchange.bot`, `exchange.copy` (CPY-50). |
| XAD-10 | Dashboard: volume per product, open interest, binary pool P&L, insurance fund, hot wallet balances vs limits, reconciliation status, feed health. |
| XAD-12 | Assets and networks (WAL-2..5): list, add, edit limits and fees, enable/disable deposit, withdraw or the asset. |
| XAD-20 | Binary symbols: payout, limits, exposure, enable; round browser with prices and settlement status. |
| XAD-21 | Markets: create spot and perp symbols (assets, tick, lot, fees, leverage, tiers), halt / resume / reduce-only. Spot, staff operations of tag `admin-spot`, each behind `exchange:markets_write` (refusal → 403 `PERMISSION_REQUIRED`, audited) and audited with before and after: `adminCreateSpotMarket` `POST /v1/admin/spot/markets` (`symbol` 1–20 of `A-Z0-9`, `baseAssetId`, `quoteAssetId` from the asset registry (WAL-2; unknown, equal or disabled → 422), `tickSize`, `stepSize`, `minNotional`, `priceBandBps`, `makerFeeBps`, `takerFeeBps`, `marketMaxSlippageBps`; the asset scales are copied from the registry; sizes that make no whole engine units (SPT-10) → 422; an existing symbol → 409 `MARKET_EXISTS`; a new market is `TRADING`, and when `ENGINE_SHARDS` names it the API appends its `Open` (SPT-14)), `adminHaltSpotMarket` `POST /v1/admin/spot/markets/{symbol}/halt` and `adminResumeSpotMarket` `POST /v1/admin/spot/markets/{symbol}/resume` (404 `UNKNOWN_SYMBOL`; a repeat is a no-op answering the market; the status is the gateway's halt of SPT-9, so the book and its resting orders are untouched). All answer the market (`SpotMarket` of `listSpotMarkets`). The console page `/admin/markets` lists the markets (`listSpotMarkets`) with a create form, halt and resume. The development seed (`oxb_bin_cli seed`) creates BTCUSDT and ETHUSDT where absent. |
| XAD-22 | Market-maker bot: status, inventory, start/stop (kill switch). |
| XAD-30 | Withdrawals queue: approve / reject above threshold (WAL-21), with member history; approval needs a second staff member when amount > `WITHDRAW_DUAL_THRESHOLD` (four-eyes). |
| XAD-31 | Ledger: member balances and entries (read), reconciliation runs and drift (LED-50), manual `adjustment` entries with reason, four-eyes. |
| XAD-32 | Risk: positions near liquidation, liquidations, funding history, insurance fund flows. |

## Parity notes

Exchange admin consoles are not public; parity applies only to the parameters staff edit (symbol
filters, leverage brackets, funding caps, network fees and limits), which use the same names as
the compat API's exchangeInfo.
