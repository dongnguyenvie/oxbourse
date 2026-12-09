---
title: Market data
description: External exchange WebSocket feeds, index price, candles, trades and book streams, WebSocket fan-out with backpressure.
order: 33
prefixes: [MKD]
covers: 'External exchange feeds, index price (median, staleness), candles, internal trades and depth, public market-data streams, fan-out and backpressure'
---

# Market data

Service `marketdata` (`crates/modules/marketdata`, `crates/infra/feeds`, the index in
`crates/infra/index`). Ideas from barter-rs
(MIT) and ccxt (MIT) for exchange message formats.

## External feeds and index

| ID | Rule |
|---|---|
| MKD-1 | Feed drivers for three major exchanges' public WebSocket trade/ticker streams (source names appear only in the feed adapter code), one trait `PriceFeed` with reconnect (exponential backoff, jitter, max 30 s) and heartbeat; no API keys (public streams only). A `replay` driver plays recorded ticks from a file (one JSON tick `{source, symbol, price, tsMs}` per line; instant or at the recorded pace) for tests and offline demo. A connection silent for 10 s is treated as dead and reconnected; a stream that ends (replay) stops the driver without reconnect. |
| MKD-2 | The **index price** of a symbol = median of the latest price of each source not older than `INDEX_STALE_MS` (default 3000); published every 250 ms and on change. With 1 fresh source the index is published flagged `degraded`; with 0 it is not published and dependent products pause (BIN-14, RSK-30). |
| MKD-3 | A source more than `INDEX_OUTLIER_BPS` (default 100 bps) from the median of the others is excluded from that tick and counted in a metric (`oxb_index_outliers_total{symbol,source}`). The check needs at least 3 fresh sources: with 2 there is no majority, both stay and the index is their mean. A tick where every fresh source is an outlier is not published, as with 0. |
| MKD-4 | Index ticks are events on the log (`evt.index.<symbol>`) with source prices, so binary settlement and mark price are auditable and replayable (EXC-22). |
| MKD-5 | Index mechanics (`oxb_infra_index`): the index is computed at every multiple of 250 ms of the UTC epoch from the source prices received before it, and published at each such step while a fresh source exists, so a change shows within 250 ms. A tick is `{ id, symbol, atMs, price, degraded, sources: [{ source, price, tsMs, status: used \| outlier \| stale }] }` with id `index.<SYMBOL>.<atMs>`, the message id on the log, so a tick appended twice is stored once (EXC-26). On the event log the subject of a symbol is `evt.index_<symbol>.0` (lowercase, EXC-21 subject form); `atMs` grows with the sequence. Staleness is the source timestamp against the step time; a source tick older than the one held, or not positive, is ignored. A replay of recorded ticks steps the same grid on the ticks' timestamps, so the same input gives the same ticks. Consumers name a pair with separators (`BTC-USDT`, BIN-1) by its letters and digits (`BTCUSDT`). |

## Internal market data

| ID | Rule |
|---|---|
| MKD-10 | From matching events the service builds public trades, an order-book depth view (top 20 levels and incremental diffs with sequence numbers) and candles (1m, 5m, 15m, 1h, 4h, 1d, UTC-aligned) per spot and perp symbol, stored in Postgres (candles partitioned by month). |
| MKD-11 | `candles { symbol, interval, from, to }` (REST) serves history in the shape lightweight-charts reads; binary symbols serve index candles. Store (`oxb_mod_marketdata`): `candles` (partitioned by month on `open_time`, key `kind, symbol, interval, open_time`) and `public_trades` (key `symbol, trade_id`). `kind` is `index` (built from index ticks, volume 0) or `market` (built from public trades). Every price point is folded into the six intervals at once: the open and the close follow the point's timestamp (so out-of-order points settle the same), high and low are the extremes, volume and trade count add up. A trade stored before is ignored and not folded again; an index tick folded again changes nothing. `GET /v1/candles?symbol&interval&kind&from&to` (`kind` defaults to `market`; `from` inclusive, `to` exclusive, ms since the epoch) answers `{ symbol, interval, kind, candles: [{ time, open, high, low, close, volume }] }` oldest first, `time` in UTC seconds and prices as numbers, as lightweight-charts reads them; a window of more than 1500 candles, an unknown interval or kind, a bad symbol or `to <= from` is a 422. |
| MKD-12 | A depth snapshot carries `lastUpdateId`; a client applies diffs with `U ≤ lastUpdateId+1 ≤ u` and resyncs on a gap. |
| MKD-13 | The spot feed (`oxb_app::marketdata`) reads `evt.spot.<shard>` from sequence 1 and keeps a view per symbol: depth levels (price in ticks → lots), the resting orders that tell a cancel its level, a per-symbol update id and trade id. A record that changes a level publishes one `depth.<symbol>` diff `{ U, u, b, a }` (`U = u` = the next update id; levels `[price, qty]` as decimal strings in ticks and lots, qty `0` removes the level, bids best first); each fill publishes `trades.<symbol>` `{ id, price, qty, takerSide }` with no member or order ids; the ticker `{ last, bid, ask }` goes out when it changed. `MarketBoard::depth_snapshot` serves the top 20 levels per side with `lastUpdateId` equal to the id of the last diff applied. |

## Fan-out

| ID | Rule |
|---|---|
| MKD-20 | Public streams (`trades.<symbol>`, `depth.<symbol>`, `ticker.<symbol>`, `candles.<symbol>.<interval>`, `index.<symbol>`, `mark.<symbol>`) go out on the realtime WebSocket (XAP-20); each `api` replica subscribes once per stream to the internal bus (pub/sub topic `realtime:stream:<stream>`, on its first socket of the stream, dropped after its last) and fans the same encoded frame out to its clients. A client sends `{ op: "subscribe" \| "unsubscribe", streams, id? }`; the reply is `subscribed` / `unsubscribed` `{ id, streams }` or `streamError` `{ id, code, streams }` (`STREAM_UNKNOWN` for a name that is not a public stream, `TOO_MANY_STREAMS` above 64 streams per socket; nothing changes). A symbol is 1–32 of `A-Z0-9`; intervals are those of MKD-10. A stream frame is `{ type: <stream>, data }`. Implemented in `oxb_infra_realtime` (`streams`, `StreamSender::send_to_stream`). |
| MKD-21 | Backpressure: each client has a bounded send queue (`WS_CLIENT_QUEUE`, default 1024 messages). Depth and ticker are **conflated** (only the newest pending one per stream is kept); trades are dropped oldest-first with a `gap` notice; a client whose queue stays full for `WS_SLOW_MS` (5 s) is disconnected with close code 4008. Candles, index and mark are conflated too; a conflated stream holds at most one queued frame, so the queue never exceeds the bound by more than the socket's streams. A dropped trade is reported by a `gap` frame `{ stream, dropped }` sent before the client's next frames; a dropped depth diff shows as a sequence gap and the client resyncs (MKD-12). A private or member event that finds the queue full closes the socket with 4008 at once (it would be missed, ENG-37). A write blocked on a slow client yields to the close. |
| MKD-25 | Public stream frame `data` shapes (`{ type: <stream>, data }`; prices and quantities are decimal strings except in `candles`, which match the REST candle so the chart takes both unchanged). `trades.<symbol>`: `{ id, symbol, price, qty, side, tsMs }` (`side` = the taker's side, `buy` \| `sell`). `depth.<symbol>`: `{ symbol, lastUpdateId, U, u, bids: [[price, qty]], asks: [[price, qty]] }`, a diff of the levels that changed (qty `"0"` removes the level) applied by MKD-12; the first frame of a subscription is the top-20 snapshot with `U = u = lastUpdateId` and `snapshot: true`. `ticker.<symbol>`: `{ symbol, last, bid, ask, open24h, high24h, low24h, volume24h, quoteVolume24h, change24hPct, tsMs }`. `index.<symbol>`: `{ symbol, price, degraded, atMs }` (the MKD-5 tick without its sources). `mark.<symbol>`: the mark frame of MKD-23. `candles.<symbol>.<interval>`: the candle being built, `{ time, open, high, low, close, volume }` exactly as an item of the REST `candles` answer (MKD-11): `time` = open time in UTC seconds, the five values numbers; a frame with the same `time` replaces the one before it (the chart calls `series.update`), a larger `time` opens the next candle; binary symbols stream index candles (volume 0). |
| MKD-26 | Anonymous sockets (XAP-20): `GET /v1/realtime` without credentials upgrades to an anonymous socket that may subscribe to public streams only (every stream of MKD-20; there is no member topic, no private stream and no room, and the session re-check does not apply). An invalid token is a 401, never an anonymous socket. Connections are capped per client IP (`REALTIME_ANON_MAX_PER_IP`, default 4; the IP is the one `TRUST_PROXY_HOPS` resolves) and in all (`REALTIME_ANON_MAX_TOTAL`, default 10000) on each process: the socket past a cap is accepted and closed with `4029`, so the client sees the code. The origin check, queue bound, conflation and 4008 of MKD-21 apply as for a member. Implemented in `oxb_infra_realtime` (`Hub::upgrade_anonymous`). |
| MKD-22 | One replica sustains ≥ 20 k connected clients and ≥ 200 k messages/s outbound on reference hardware (load test in the market-data plan). |
| MKD-23 | A mark tick (RSK-1, RSK-8) is `{ id, symbol, atMs, markPrice, indexPrice, basis, basisEma, source: mid \| last \| none, indexId, degraded }` on the event log (`evt.mark_<symbol>.0`, integers as decimal strings); the `mark.<symbol>` frame data is `{ symbol, atMs, markPrice, indexPrice, degraded }`, prices in ticks of the perp symbol as integer strings (EXC-10), `degraded` from the index tick (MKD-2). |
| MKD-29 | The feed of MKD-13 also runs on the perp shards (`evt.perp.<shard>`, FUT-20) in the `api` process, publishing the perp books, trades and tickers under their perp symbols (`depth.BTCUSDTPERP`); the risk service keeps its own copy of the books without publishing (RSK-8). |

## Parity notes

Matches: stream names and payload fields in the compat surface (`<symbol>@trade`, `@depth`,
`@depth20`, `@kline_<interval>`, `@markPrice`, `@ticker`), diff-depth sync method (MKD-12),
kline intervals, index from several exchanges (a median here, MKD-2). Changes: the
index sources are other exchanges' public feeds. Out of scope: aggTrades, rolling-window tickers
beyond 24 h, historical trades export.
