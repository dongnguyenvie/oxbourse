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
| XAP-3 | Members may create **API keys** (label, scopes `READ`, `TRADE`, never `WITHDRAW` in v1, optional IP allow-list); the secret is shown once and stored only encrypted under `APP_ENCRYPTION_KEY` (an HMAC check needs the secret itself, so a one-way hash cannot verify it), never logged. Requests sign `timestamp + method + path + body` with HMAC-SHA256 (XAP-7); `recvWindow` default 5 s; replay of a signature → `SIGNATURE_REPLAY`. |
| XAP-4 | Rate limits in Redis (the shared fixed-window limiter, memory when no Redis) per member and per IP: orders 50/s burst 100 (100 per 2 s window), other calls 20/s (20 per 1 s window); over limit → 429 `RATE_LIMITED` with `Retry-After`. A signed request is counted when it is verified (XAP-7) on its member (every key of the member together) and on its IP; the order class is the place and cancel operations. |
| XAP-5 | Order endpoints answer after the engine accepts or rejects the command (≤ 1 s timeout → 202 `ORDER_PENDING` with the order id to poll); they never answer success before the command is durable on the log. |
| XAP-6 | API key operations (tag `apikeys`, member bearer session only, never a signed request): `createApiKey` (`POST /v1/api-keys`: `label` 1–64 characters after trimming, `scopes` a non-empty set of `READ`/`TRADE` (any other value, `WITHDRAW` included, → 422), `ipAllowlist` at most 20 IPv4/IPv6 addresses, none = any IP) answers 201 with the key `id`, the public `apiKey` (`oxb` + 40 hex) and the `secretKey` (64 hex, 32 random bytes), the only time the secret is returned; a member has at most 20 live keys (`API_KEY_LIMIT`, 409). `listApiKeys` (`GET /v1/api-keys`, a page newest first) lists the live keys without secret, with `lastUsedAt`. `revokeApiKey` (`DELETE /v1/api-keys/{id}`) revokes a key for good (the next signed request with it fails); another member's or a revoked key → 404. Keys of a deleted member are deleted with the account (ENG-129). |
| XAP-7 | A signed request sends `X-OXB-APIKEY: <apiKey>` and either the native headers `X-OXB-TIMESTAMP` (ms since the epoch), optional `X-OXB-RECV-WINDOW` and `X-OXB-SIGNATURE` = hex HMAC-SHA256 of `timestamp + METHOD + path?query + body` under the secret, or the compat params `timestamp`, `recvWindow`, `signature` = hex HMAC-SHA256 of the query string without `signature` followed by the body (XAP-30). Checks in order: unknown or revoked key → 401 `API_KEY_INVALID`; an allow-list without the client IP → 403 `IP_NOT_ALLOWED`; `recvWindow` outside 1..60 000 ms → 400 `BAD_REQUEST`; a timestamp more than 1 s ahead of the server or older than `recvWindow` → 401 `TIMESTAMP_OUT_OF_WINDOW`; a wrong signature (constant-time compare) → 401 `SIGNATURE_INVALID`; the same signature of the same key seen within `recvWindow` + 1 s → 401 `SIGNATURE_REPLAY`; the rate limits (XAP-4); the operation's scope missing (`TRADE` for place and cancel, `READ` or `TRADE` for reads) → 403 `SCOPE_REQUIRED`. `lastUsedAt` is written at most once a minute per key. |
| XAP-20 | One WebSocket (`/v1/realtime`, foundation realtime module) carries public market streams (MKD-20) and private ones: `orders`, `trades`, `balances`, `positions`, `binary.order`, `transfers`, `deposits`, `withdrawals`. Private streams need the session or an API-key signed auth message; a socket with no credentials is anonymous and reads public streams only, capped per IP (MKD-26). |
| XAP-21 | Every private message carries a per-member monotonically increasing sequence; a client that sees a gap refetches over REST. |

## Compat API and parity notes

| ID | Rule |
|---|---|
| XAP-30 | The compat API (EXC-100) serves `/api/v3/{ping,time,exchangeInfo,depth,trades,klines,ticker/24hr,order,openOrders,allOrders,myTrades,account}` and `/fapi/v1/{exchangeInfo,depth,klines,premiumIndex,fundingRate,order,openOrders,allOrders,userTrades,positionRisk,leverage,marginType,positionSide/dual,leverageBracket}` with the widespread param names, an `X-OXB-APIKEY` header, `signature` query param (HMAC-SHA256), `recvWindow`, and errors `{ code, msg }` with a documented code table. |
| XAP-31 | User data stream: `POST /api/v3/userDataStream` (and `/fapi/v1/listenKey`) returns a `listenKey` valid 60 min, extended by `PUT`; the WebSocket `/ws/<listenKey>` pushes `executionReport`, `outboundAccountPosition`, `ORDER_TRADE_UPDATE`, `ACCOUNT_UPDATE`, `MARGIN_CALL`. |
| XAP-32 | A contract test suite runs a ccxt-style client (a ccxt exchange class subclassed with Oxbourse base URLs, in a dev-only test package) against the compat API for: exchangeInfo, place/cancel/query orders, balances, positions, user stream. |

Out of scope: weight-based rate-limit headers beyond `X-OXB-USED-WEIGHT`, SAPI wallet endpoints
(deposits and withdrawals are native API only), websocket API (order placement over WS).
