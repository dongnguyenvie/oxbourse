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
| XUI-2 | Charts use TradingView **lightweight-charts** (Apache-2.0, attribution notice kept as its licence requires) fed by `candles` + realtime candles; no other charting library. The web chart (`features/chart`, `CandleChart`) loads the last 500 candles of the symbol, interval and kind, subscribes to `candles.<symbol>.<interval>` (MKD-20; a frame's `data` is one candle in the shape of `candles`: `{ time, open, high, low, close, volume }`) and updates the open candle in place; a change of symbol or interval moves the subscription, a reconnect refetches the history (XUI-8), and colours come from the theme tokens, repainted when the theme flips. |
| XUI-3 | Binary screen: symbol and round length tabs, live index chart with the open price line, countdown to lock and settle, Up/Down buttons with stake presets, payout preview, my open stakes and results. |
| XUI-4 | Spot screen: chart, order book (depth with grouping), recent trades, order form (limit/market, % of balance slider), open orders, order and trade history. |
| XUI-5 | Futures screen: spot layout plus leverage and margin controls, mark/index/funding countdown, TP/SL on the form, positions table with liquidation price, add/remove margin, close at market. |
| XUI-6 | Wallet: balances per wallet type, transfer dialog, deposit address with QR and the Sepolia warning, withdraw form with OTP step-up, history. |
| XUI-7 | All numbers render from decimal strings (EXC-12) with per-symbol precision; colours for up/down are tokens, and the app supports light and dark. |
| XUI-8 | Realtime state is applied per XAP-21 and MKD-12; on reconnect the screens resync without a page reload. |
| XUI-9 | Every text key exists in EN and VI (ENG-84..88). |
| XUI-10 | The spot screen is `/app/trade/spot/:symbol` (signed-in members; the `/app` guard applies). Grid `[chart 1fr \| book 288 \| form 304]` with the order tabs under the chart; at 1100px the book and the form share a row under the chart; under 760px one column with a sticky buy / sell bar that jumps to the form. The form places `LIMIT` (GTC, IOC, FOK, post-only) and `MARKET` orders (a market buy by quote amount) through `placeSpotOrder` with one `Idempotency-Key` per attempt (XAP-2); stop orders are spot v2 (SPT-2) and the form says so. Before sending it checks the price against `tickSize`, the quantity against `stepSize`, the order value against `minNotional` and the amount against the spot wallet's available balance, on scaled integers only (XUI-7); the % slider fills a size rounded down to a whole lot. Tabs: open orders (cancel one or all), order history, trade history (paged, newest first) and the spot balances of the two assets; they reload on a private `orders` / `trades` frame, after a reconnect and every 5 s. The order book loads its snapshot from `getSpotDepth` (SPT-28). |
| XUI-11 | The member nav (left rail and bottom tab bar) has a `Trade` item (EN `Trade`, VI `Giao dịch`) linking to `/app/trade/spot/BTCUSDT` that stays active on any `/app/trade/spot/:symbol`. The orders, history, trades and balances tabs of the spot screen reload on the private `orders`, `trades` and `balances` frames (SPT-29, XAP-20) and keep their 5 s poll as the fallback. |
| XUI-17 | Wallet deposit and withdraw (XUI-6): `Deposit` shows `depositAddress` (WAL-10) as text, copy button and QR, with the Sepolia-only warning and each network's confirmations. `Withdraw` takes asset, chain (the asset's `withdraw_enabled` networks), destination address and an amount typed as a decimal, parsed to integer minor units at the asset scale without floats (EXC-12); a bad address, an amount above zero's scale or above the available funding balance is refused before the request. Sending needs a fresh email step-up (SEC-9, WAL-20): the form emails a code (`requestStepUpOtp`), the member types the 6 digits (`verifyStepUpOtp`), and `createWithdrawal` goes out with one idempotency key per form (WAL-25); a `STEP_UP_REQUIRED` answer asks for a new code. The history lists `myWithdrawals` with status (WAL-21), a staff-review note while `requested` with `reviewRequired`, and the tx hash once signed; four-eyes approval is a staff action (XAD-30) and never shown as a member control. |
| XUI-13 | The binary screen is `/app/trade/binary/:symbol` with the index symbol (`BTCUSDT`); the length tab (1m, 5m) picks the binary symbol `BTC-USDT-1M` / `-5M` (BIN-1) and its `binary.round.<SYMBOL>` stream (BIN-25). It shows the round that takes bets (countdown to lock, payout %, stake totals), the live round (open price drawn as a line on the index chart, countdown to settle), the stake form, my orders (`binary.order`, a gap in `seq` refetches) and the finished rounds. The stake is typed as decimal text and parsed to minor units without floats (XUI-7), the payout preview is `stake + floor(stake × rate)` (BIN-22); orders go to the book of the active mode (PAP-3, PAP-7), `paper` until the member picks `live` (remembered in the browser, never switched by the app), and the paper faucet credits `funding`, so the screen offers the move to the `binary` wallet. Navigation: a Binary entry in the member app nav. |

## Parity notes

Matches: the familiar layout of a trading screen (chart centre, order book and trades beside it,
order form below or beside, tabs below for open orders, order history, trade history, positions,
assets), leverage and margin-mode controls on the futures form. Changes: own brand, colours and
copy (no other exchange's name, logo, icons or copied text), a binary screen. Out of scope: copy trading,
grid bots, convert, P2P.
