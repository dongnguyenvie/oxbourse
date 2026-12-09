---
title: Spot
description: Spot CLOB with price-time priority matching, order types, fees, event sourcing, snapshots and replay.
order: 35
prefixes: [SPT]
covers: 'Spot symbols, order types and validation, price-time matching, self-trade prevention, fees, engine events, snapshot and replay, settlement to the ledger'
---

# Spot

Engine crate `crates/engines/matching` (pure, no IO) and service `matching`. Ideas from
dingir-exchange (Apache-2.0 / check before copying, OSS-3).

## Orders and matching

| ID | Rule |
|---|---|
| SPT-1 | One order book per symbol, owned by one thread of a matching shard (EXC-23); the book is a price-level map (BTreeMap of price → FIFO queue) with O(1) cancel by order id. Crate `oxb_engine_matching`: prices in ticks and sizes in lots as integers (converted by the gateway), FIFO queues as linked slots in one arena indexed by order id; a fill reduces a resting order in place and keeps its queue position. |
| SPT-2 | Order types: `LIMIT` (GTC, IOC, FOK, post-only), `MARKET` (by size or by quote amount, with a slippage cap `MARKET_MAX_SLIPPAGE_BPS`). Stop orders are spot v2. |
| SPT-3 | Validation before the engine: tick size, lot size, min notional, price band (± `PRICE_BAND_BPS` from last/index), member funds held (LED-10) for the worst case; errors `INVALID_TICK`, `INVALID_LOT`, `MIN_NOTIONAL`, `PRICE_BAND`, `INSUFFICIENT_FUNDS`. |
| SPT-4 | Matching is **price-time priority**: best price first, then earliest accepted sequence. A taker fills against resting makers until filled, limit price crossed, or book empty; the remainder rests (GTC), is cancelled (IOC, MARKET), or the whole order is rejected before any fill (FOK); post-only that would take is rejected. |
| SPT-5 | Self-trade prevention: an incoming order never fills a resting order of the same member; mode `cancel-newest` (default). |
| SPT-6 | Fees: maker / taker rates per symbol (default 0.10 % / 0.10 %) in the received asset, rounded per EXC-11, to the `fees` account. |
| SPT-7 | Engine events: `OrderAccepted`, `OrderRejected`, `Trade` (maker, taker, price, size, fees), `OrderCancelled`, `OrderDone`, each with shard sequence. The ledger-writer turns `Trade` into one balanced entry (both members, both assets, fees) and releases holds; keys per LED-20. |
| SPT-8 | `cancelOrder`, `cancelAllOrders { symbol? }`, `openOrders`, `orderHistory`, `myTrades` (paged). Cancel of a filled or unknown order → `ORDER_NOT_OPEN`. |
| SPT-9 | Halting a symbol (XAD-21) stops new orders and keeps cancels; resuming does not reorder the book. |

## Durability and tests

| ID | Rule |
|---|---|
| SPT-20 | Snapshots and replay as EXC-24; a replay test feeds 1 M random commands, snapshots at random points, restarts from each and asserts identical events and book (EXC-22). |
| SPT-21 | Property tests: the book is never crossed after an event; Σ filled ≤ order size; every trade price respects both limits; holds released = filled + cancelled. |
| SPT-22 | Criterion benchmarks for place/cancel/match mixes with the targets of EXC-27. |

## Parity notes

Matches: order types `LIMIT`, `MARKET` (`quantity` or `quoteOrderQty`), `LIMIT_MAKER` (post-only),
`timeInForce` GTC/IOC/FOK, `newClientOrderId`, exchangeInfo filters `PRICE_FILTER` (tickSize),
`LOT_SIZE` (stepSize), `NOTIONAL` (minNotional), `PERCENT_PRICE` (price band), self-trade
prevention mode names, maker/taker fees, order statuses (`NEW`, `PARTIALLY_FILLED`, `FILLED`,
`CANCELED`, `REJECTED`, `EXPIRED`). Changes: one default STP mode. Out of scope v1: `STOP_LOSS`,
`TAKE_PROFIT`, OCO/OTO (spot v2), iceberg, trailing stop, margin orders.
