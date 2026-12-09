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
| XUI-14 | The futures positions tab (`features/futures-positions`, XUI-5) lists the member's open positions from `listFuturesPositions` (FUT-14): contract and leverage, direction (also as text), size, entry, mark and liquidation price (RSK-13), margin and unrealized PnL, all as the API's decimal strings (XUI-7); it reloads on the private `positions` frame (FUT-17), after a reconnect and every 5 s. **Close** asks first, then sends a reduce-only `MARKET` order on the other side for the whole size through `placeFuturesOrder` (FUT-4, FUT-12). **Margin** adds or removes through `adjustFuturesMargin` (RSK-10, RSK-11): the amount is checked on scaled integers (positive, at most the settle asset's decimals, an add within the futures wallet's available balance) and the removable part is the server's answer (`INSUFFICIENT_MARGIN`; a flat position → `NO_POSITION`). Each attempt carries one `Idempotency-Key` (XAP-2). |
| XUI-15 | The futures screen is `/app/trade/futures/:symbol` (signed-in members; the `/app` guard applies): the spot grid, `[chart 1fr \| book 288 \| form 304]` with the positions tab (XUI-14) under the chart, one column under 1100px with a sticky long / short bar that jumps to the form. The form (`features/futures-trade`) places `LIMIT` (GTC, IOC, FOK, post-only) and `MARKET` orders through `placeFuturesOrder` with one `Idempotency-Key` per attempt (XAP-2), with a reduce-only switch (FUT-4) and a leverage slider from 1 up to the market's `maxLeverage` (RSK-10); a leverage different from the open position's is set first through `setFuturesLeverage`. Before sending it checks the leverage, the price against `tickSize`, the quantity against `stepSize`, the order value against `minNotional` and the initial margin (`notional / leverage`, rounded up, valued at the limit price or the mark price) against the futures wallet's available balance (skipped when reduce-only), on scaled integers only (XUI-7); the % slider fills a size of that share of the available balance times the leverage, rounded down to a whole lot. Stop orders and TP/SL are XUI-16; the order book loads its snapshot from `getFuturesDepth` and follows `depth.<symbol>` (FUT-20, MKD-12). |
| XUI-16 | The futures form also places `STOP_MARKET` and `STOP_LIMIT` orders (a stop price, the limit price for a stop-limit, the trigger on the mark or the last price) and attaches a take-profit and a stop-loss price to a `LIMIT`, `MARKET` or stop order (`takeProfitPrice`, `stopLossPrice`, FUT-18). Before sending it checks each stop, take-profit and stop-loss price against `tickSize` (XUI-7) and, against the reference (the limit price, else the mark), that a buy's take-profit is above and its stop-loss below (a sell the other way). The order book panel is the spot one (`features/spot-market` `OrderBookPanel`, XUI-10) fed by `getFuturesDepth` and `depth.<symbol>` of the perp symbol, scaled by the market's `tickSize` and `stepSize`. |

## Parity notes

Matches: the familiar layout of a trading screen (chart centre, order book and trades beside it,
order form below or beside, tabs below for open orders, order history, trade history, positions,
assets), leverage and margin-mode controls on the futures form. Changes: own brand, colours and
copy (no other exchange's name, logo, icons or copied text), a binary screen. Out of scope: copy trading,
grid bots, convert, P2P.
