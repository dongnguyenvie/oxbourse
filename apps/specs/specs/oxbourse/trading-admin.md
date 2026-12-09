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
| XAD-1 | New permissions: `exchange.assets`, `exchange:markets_write` (admin role, spot markets), `exchange.risk`, `exchange.wallet.approve`, `exchange:ledger_read`, `exchange:ledger_adjust`, `exchange.bot`, `exchange.copy` (CPY-50). Persisted as `PermissionKey` values in the `resource:verb` form: `exchange.assets` (write) is `exchange:assets_write` and `exchange.wallet.approve` is `exchange:wallet_approve`, `exchange:ledger_read` and `exchange:ledger_adjust` are the ledger pair (XAD-33, XAD-34), all granted to the `admin` role only (`moderator` gets none); the other keys are added with their phases. |
| XAD-10 | Dashboard: volume per product, open interest, binary pool P&L, insurance fund, hot wallet balances vs limits, reconciliation status, feed health. |
| XAD-12 | Assets and networks (WAL-2..5, WAL-8): list, add, edit limits and fees, enable/disable deposit, withdraw or the asset. Pages `/admin/assets` (table of assets with their networks and flags, add-asset dialog, enable switch) and `/admin/assets/{code}` (the networks of one asset: add network, edit limits, fee and confirmations, deposit and withdraw switches); needs `exchange:assets_write`, and every write is in the audit log. Turning a flag off asks for confirmation. |
| XAD-20 | Binary symbols: payout, limits, exposure, enable; round browser with prices and settlement status. |
| XAD-21 | Markets: create spot and perp symbols (assets, tick, lot, fees, leverage, tiers), halt / resume / reduce-only. Spot, staff operations of tag `admin-spot`, each behind `exchange:markets_write` (refusal → 403 `PERMISSION_REQUIRED`, audited) and audited with before and after: `adminCreateSpotMarket` `POST /v1/admin/spot/markets` (`symbol` 1–20 of `A-Z0-9`, `baseAssetId`, `quoteAssetId` from the asset registry (WAL-2; unknown, equal or disabled → 422), `tickSize`, `stepSize`, `minNotional`, `priceBandBps`, `makerFeeBps`, `takerFeeBps`, `marketMaxSlippageBps`; the asset scales are copied from the registry; sizes that make no whole engine units (SPT-10) → 422; an existing symbol → 409 `MARKET_EXISTS`; a new market is `TRADING`, and when `ENGINE_SHARDS` names it the API appends its `Open` (SPT-14)), `adminHaltSpotMarket` `POST /v1/admin/spot/markets/{symbol}/halt` and `adminResumeSpotMarket` `POST /v1/admin/spot/markets/{symbol}/resume` (404 `UNKNOWN_SYMBOL`; a repeat is a no-op answering the market; the status is the gateway's halt of SPT-9, so the book and its resting orders are untouched). All answer the market (`SpotMarket` of `listSpotMarkets`). The console page `/admin/markets` lists the markets (`listSpotMarkets`) with a create form, halt and resume. The development seed (`oxb_bin_cli seed`) creates BTCUSDT and ETHUSDT (tick 0.01, step 0.0001, so each lot at one tick is whole USDT minor units) where absent. |
| XAD-22 | Market-maker bot: status, inventory, start/stop (kill switch). Staff operations of tag `admin-spot`, each behind `exchange:markets_write` (refusal → 403 `PERMISSION_REQUIRED`, audited): `adminGetMmBot` `GET /v1/admin/spot/mm-bot` answers `MmBot` (`enabled` = `MM_ENABLED`, `killed` = the kill file `MM_KILL_FILE` exists, `running` = enabled and not killed, `memberId` or null, `symbols`, and per symbol the net base position `inventory` from the member's fills); `adminStopMmBot` `POST /v1/admin/spot/mm-bot/stop` creates the kill file, so the bot cancels its whole ladder and stays out (PAP-12); `adminStartMmBot` `POST /v1/admin/spot/mm-bot/start` removes it. Both answer `MmBot`; a repeat is a no-op and not audited; a change is audited (`mm_bot.stop`, `mm_bot.start`, entity `MmBot`, before and after `{ killed }`). The API and the bot read the same `MM_KILL_FILE` (same host or shared volume); a process with no `MM_*` settings answers `enabled` false. |
| XAD-30 | Withdrawals queue: approve / reject above threshold (WAL-21), with member history; approval needs a second staff member when amount > `WITHDRAW_DUAL_THRESHOLD` (four-eyes). |
| XAD-31 | Ledger: member balances and entries (read), reconciliation runs and drift (LED-50), manual `adjustment` entries with reason, four-eyes. |
| XAD-32 | Risk: positions near liquidation, liquidations, funding history, insurance fund flows. |
| XAD-33 | Ledger read and reconciliation (XAD-31): `exchange:ledger_read` reads a member's balances and postings (by member id, real or paper book), the reconciliation runs newest first and the drift rows of one run; `exchange:ledger_adjust` also queues a run now (`trigger = staff`, audit `ledger.reconciliation.run`). A run only records drift (LED-50). Both permissions belong to the `admin` role. |
| XAD-34 | Four-eyes adjustment (XAD-31): a staff member with `exchange:ledger_adjust` requests an adjustment of one member wallet (member, asset, book, wallet type, `credit` raises or `debit` lowers the member's `available`, amount > 0 in minor units, reason 1..500 characters); nothing is posted while it is `pending`. A second staff member with the same permission approves it, which posts one balanced `adjustment` entry between the member's `available` account and the system account `adjustment` (idempotency key `adjustment:<id>`, LED-20; a debit beyond available is `INSUFFICIENT_FUNDS` and the request stays pending), or rejects it with an optional note. The requester can never decide their own request (`FOUR_EYES_REQUIRED`, 403); a decided request answers `ADJUSTMENT_DECIDED` (409). Request, approval and rejection are audit-logged (`ledger.adjustment.request` / `.approve` / `.reject`) with before and after. |

## Parity notes

Exchange admin consoles are not public; parity applies only to the parameters staff edit (symbol
filters, leverage brackets, funding caps, network fees and limits), which use the same names as
the compat API's exchangeInfo.
