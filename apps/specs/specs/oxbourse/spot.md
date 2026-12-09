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
| SPT-2 | Order types: `LIMIT` (GTC, IOC, FOK, post-only), `MARKET` (by size or by quote amount, with a slippage cap `MARKET_MAX_SLIPPAGE_BPS`, default 500). Stop orders are spot v2. Engine: the cap price is the best opposite price at arrival ± the cap, rounded towards it; a market order on an empty opposite side is rejected (`NoLiquidity`); a quote-sized order spends (buy) or receives (sell) at most its amount in whole lots and is done when less than one lot is left at the next price. |
| SPT-3 | Validation before the engine: tick size, lot size, min notional, price band (± `PRICE_BAND_BPS` from last/index), member funds held (LED-10) for the worst case; errors `INVALID_TICK`, `INVALID_LOT`, `MIN_NOTIONAL`, `PRICE_BAND`, `INSUFFICIENT_FUNDS`. |
| SPT-4 | Matching is **price-time priority**: best price first, then earliest accepted sequence. A taker fills against resting makers until filled, limit price crossed, or book empty; the remainder rests (GTC), is cancelled (IOC, MARKET), or the whole order is rejected before any fill (FOK); post-only that would take is rejected. A trade is at the maker's price. Engine rejects (`OrderRejected`, nothing traded): duplicate resting id, zero size, worst-case amounts or fees overflowing `u128` minor units, post-only that would take, FOK that cannot fill in full now, market with no liquidity. |
| SPT-5 | Self-trade prevention: an incoming order never fills a resting order of the same member; mode `cancel-newest` (default): matching stops at the first resting order of the same member, the incoming remainder is cancelled (reason `SelfTrade`, fills before it stand) and the resting order stays; a FOK that would reach it is rejected. |
| SPT-6 | Fees: maker / taker rates per symbol (default 0.10 % / 0.10 %) in the received asset, rounded per EXC-11, to the `fees` account. Engine: per symbol `maker_fee_bps` / `taker_fee_bps` (≤ 10 000); one lot is `base_per_lot` base minor units and one lot at one tick `quote_per_tick_lot` quote minor units; the buyer's fee is on the base received, the seller's on the quote received, `ceil(amount × bps / 10 000)`. |
| SPT-7 | Engine events: `OrderAccepted`, `OrderRejected`, `Trade` (maker, taker, price, size, fees), `OrderCancelled`, `OrderDone`, plus `OrderRested` and `CancelRejected` (`ORDER_NOT_OPEN`), each with shard sequence (stamped by the matching service; the engine emits in a deterministic order). Per placed order: `OrderAccepted`, `Trade`s (each followed by `OrderDone` of a maker filled in full), then one of `OrderRested`, `OrderCancelled` (reason `User`, `Expired` for an IOC / FOK / market remainder, `SelfTrade`) or `OrderDone`; or `OrderRejected` alone. `cancelAllOrders` cancels in book order (bids best first, then asks). The ledger-writer turns `Trade` into one balanced entry (both members, both assets, fees) and releases holds; keys per LED-20. |
| SPT-8 | `cancelOrder`, `cancelAllOrders { symbol? }`, `openOrders`, `orderHistory`, `myTrades` (paged). Cancel of a filled or unknown order → `ORDER_NOT_OPEN`. |
| SPT-9 | Halting a symbol (XAD-21) stops new orders and keeps cancels; resuming does not reorder the book. |

## Durability and tests

| ID | Rule |
|---|---|
| SPT-20 | Snapshots and replay as EXC-24; a replay test feeds 1 M random commands, snapshots at random points, restarts from each and asserts identical events and book (EXC-22). |
| SPT-21 | Property tests: the book is never crossed after an event; Σ filled ≤ order size; every trade price respects both limits; holds released = filled + cancelled. |
| SPT-22 | Criterion benchmarks for place/cancel/match mixes with the targets of EXC-27. |
| SPT-23 | Shard streams (EXC-21): a command record is `Open { symbol, spec }` or `Book { symbol, command }`; a symbol enters a shard only through `Open` (open already → `AlreadyOpen`, spec refused → `InvalidSpec`), so a replay rebuilds it; a `Place` takes its record's stream sequence as its priority sequence (SPT-4). Each command record gives exactly one event record `{ seq, symbol, outcome }`, outcome `Opened`, `AlreadyOpen`, `InvalidSpec`, `UnknownSymbol`, `Events` (SPT-7, possibly none) or `Malformed` (did not decode), appended with `expectLast = seq − 1` and message id `evt.<engine>.<shard>:<seq>`: event sequence = command sequence. Service `oxb_app::matching`, engine name `spot`. |
| SPT-24 | Record and snapshot bytes: `oxb_engine_matching::codec`, hand-written, little-endian integers, one tag byte per variant, a format byte first (`0xC1` command, `0xE1` event, `0x51` snapshot), so equal values give equal bytes (EXC-22). |
| SPT-25 | Snapshot (EXC-24): the last sequence and every open book (symbol, spec, resting orders bids best first then asks, each level oldest first), books by symbol. Taken in-band right after each sequence that is a multiple of `SNAPSHOT_EVERY` and at clean shutdown, written once every event record up to it is published, to `snapshots/<engine>/<shard>/<seq, 20 digits>.bin`, then the pointer `snapshots/<engine>/<shard>/latest`. Restart: the newest snapshot, then the commands after it; a replayed command whose event record is already published is not appended again but compared byte for byte with it, and a difference stops the shard (`Diverged`); a snapshot past the event stream, or a gap in the command stream, stops it too. |
| SPT-26 | One thread per open book (EXC-23) with a bounded queue (1 024); results are published in command order. At most `ENGINE_MAX_INFLIGHT` commands are read and not yet published; then the shard stops reading (EXC-28). The gateway answers `ENGINE_BUSY` when a shard's command last sequence minus its event last sequence is at least `ENGINE_MAX_INFLIGHT`. |

## Parity notes

Matches: order types `LIMIT`, `MARKET` (`quantity` or `quoteOrderQty`), `LIMIT_MAKER` (post-only),
`timeInForce` GTC/IOC/FOK, `newClientOrderId`, exchangeInfo filters `PRICE_FILTER` (tickSize),
`LOT_SIZE` (stepSize), `NOTIONAL` (minNotional), `PERCENT_PRICE` (price band), self-trade
prevention mode names, maker/taker fees, order statuses (`NEW`, `PARTIALLY_FILLED`, `FILLED`,
`CANCELED`, `REJECTED`, `EXPIRED`). Changes: one default STP mode. Out of scope v1: `STOP_LOSS`,
`TAKE_PROFIT`, OCO/OTO (spot v2), iceberg, trailing stop, margin orders.
