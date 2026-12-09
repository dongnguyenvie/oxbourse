---
title: Trading web
description: Member web screens for binary, spot, futures, wallet and paper mode, with the chart and realtime.
order: 39
prefixes: [XUI]
covers: 'Web trading layout, chart (lightweight-charts), order forms, book and trades, positions, binary round screen, wallet and transfers, i18n'
---

# Trading web

Nuxt app `apps/web` (foundation `WEB`/`WSH` rules apply: shadcn-vue, Orval service layer, i18n).

| ID | Rule |
|---|---|
| XUI-1 | Navigation: Markets, Binary, Spot, Futures, Wallet, History, Settings; mode badge (PAP-3). |
| XUI-2 | Charts use TradingView **lightweight-charts** (Apache-2.0, attribution notice kept as its licence requires) fed by `candles` + realtime candles; no other charting library. |
| XUI-3 | Binary screen: symbol and round length tabs, live index chart with the open price line, countdown to lock and settle, Up/Down buttons with stake presets, payout preview, my open stakes and results. |
| XUI-4 | Spot screen: chart, order book (depth with grouping), recent trades, order form (limit/market, % of balance slider), open orders, order and trade history. |
| XUI-5 | Futures screen: spot layout plus leverage and margin controls, mark/index/funding countdown, TP/SL on the form, positions table with liquidation price, add/remove margin, close at market. |
| XUI-6 | Wallet: balances per wallet type, transfer dialog, deposit address with QR and the Sepolia warning, withdraw form with OTP step-up, history. |
| XUI-7 | All numbers render from decimal strings (EXC-12) with per-symbol precision; colours for up/down are tokens, and the app supports light and dark. |
| XUI-8 | Realtime state is applied per XAP-21 and MKD-12; on reconnect the screens resync without a page reload. |
| XUI-9 | Every text key exists in EN and VI (ENG-84..88). |
| XUI-17 | Wallet deposit and withdraw (XUI-6): `Deposit` shows `depositAddress` (WAL-10) as text, copy button and QR, with the Sepolia-only warning and each network's confirmations. `Withdraw` takes asset, chain (the asset's `withdraw_enabled` networks), destination address and an amount typed as a decimal, parsed to integer minor units at the asset scale without floats (EXC-12); a bad address, an amount above zero's scale or above the available funding balance is refused before the request. Sending needs a fresh email step-up (SEC-9, WAL-20): the form emails a code (`requestStepUpOtp`), the member types the 6 digits (`verifyStepUpOtp`), and `createWithdrawal` goes out with one idempotency key per form (WAL-25); a `STEP_UP_REQUIRED` answer asks for a new code. The history lists `myWithdrawals` with status (WAL-21), a staff-review note while `requested` with `reviewRequired`, and the tx hash once signed; four-eyes approval is a staff action (XAD-30) and never shown as a member control. |

## Parity notes

Matches: the familiar layout of a trading screen (chart centre, order book and trades beside it,
order form below or beside, tabs below for open orders, order history, trade history, positions,
assets), leverage and margin-mode controls on the futures form. Changes: own brand, colours and
copy (no other exchange's name, logo, icons or copied text), a binary screen. Out of scope: copy trading,
grid bots, convert, P2P.
