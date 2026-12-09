---
title: Trading API and realtime
description: REST operations of the exchange, API keys, rate limits, idempotency, private and public realtime streams.
order: 38
prefixes: [XAP]
covers: 'REST tags and operations for wallet, binary, spot, futures, market data; API keys with HMAC; rate limits; idempotency; WebSocket channels and auth'
---

# Trading API and realtime

The foundation's REST rules apply (ENG-58..66, ENG-585): `fooBar` operation ids, one tag per
module, problem+json errors, pages on `first`/`after`.

| ID | Rule |
|---|---|
| XAP-1 | Tags: `assets`, `wallet`, `ledger` (balances, transfers, history), `marketdata`, `binary`, `spot`, `futures`, `paper`; staff: `admin-<module>` under `/v1/admin`. |
| XAP-2 | Every order and money-moving operation takes an `Idempotency-Key` header (or body field); repeats return the first result (LED-20). |
| XAP-3 | Members may create **API keys** (label, scopes `read`, `trade`, never `withdraw` in v1, optional IP allow-list); the secret is shown once and stored hashed. Requests sign `timestamp + method + path + body` with HMAC-SHA256; ±5 s clock window; replay of a signature → `SIGNATURE_REPLAY`. |
| XAP-4 | Rate limits in Redis per member and per IP: orders 50/s burst 100, other calls 20/s; over limit → 429 with `Retry-After`. |
| XAP-5 | Order endpoints answer after the engine accepts or rejects the command (≤ 1 s timeout → 202 `ORDER_PENDING` with the order id to poll); they never answer success before the command is durable on the log. |
| XAP-20 | One WebSocket (`/v1/realtime`, foundation realtime module) carries public market streams (MKD-20) and private ones: `orders`, `trades`, `balances`, `positions`, `binary.order`, `transfers`, `deposits`, `withdrawals`. Private streams need the session or an API-key signed auth message; a socket with no credentials is anonymous and reads public streams only, capped per IP (MKD-24). |
| XAP-21 | Every private message carries a per-member monotonically increasing sequence; a client that sees a gap refetches over REST. |

## Compat API and parity notes

| ID | Rule |
|---|---|
| XAP-30 | The compat API (EXC-100) serves `/api/v3/{ping,time,exchangeInfo,depth,trades,klines,ticker/24hr,order,openOrders,allOrders,myTrades,account}` and `/fapi/v1/{exchangeInfo,depth,klines,premiumIndex,fundingRate,order,openOrders,allOrders,userTrades,positionRisk,leverage,marginType,positionSide/dual,leverageBracket}` with the widespread param names, an `X-OXB-APIKEY` header, `signature` query param (HMAC-SHA256), `recvWindow`, and errors `{ code, msg }` with a documented code table. |
| XAP-31 | User data stream: `POST /api/v3/userDataStream` (and `/fapi/v1/listenKey`) returns a `listenKey` valid 60 min, extended by `PUT`; the WebSocket `/ws/<listenKey>` pushes `executionReport`, `outboundAccountPosition`, `ORDER_TRADE_UPDATE`, `ACCOUNT_UPDATE`, `MARGIN_CALL`. |
| XAP-32 | A contract test suite runs a ccxt-style client (a ccxt exchange class subclassed with Oxbourse base URLs, in a dev-only test package) against the compat API for: exchangeInfo, place/cancel/query orders, balances, positions, user stream. |

Out of scope: weight-based rate-limit headers beyond `X-OXB-USED-WEIGHT`, SAPI wallet endpoints
(deposits and withdrawals are native API only), websocket API (order placement over WS).
