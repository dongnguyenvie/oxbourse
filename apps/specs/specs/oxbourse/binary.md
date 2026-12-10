---
title: Binary options
description: Up/Down rounds of 1m and 5m on the index price, fixed payout, stakes, settlement, pool and limits.
order: 34
prefixes: [BIN]
covers: 'Binary symbols and round schedule, placing Up/Down stakes, lock and settle on index price, payout and refund, exposure limits, history'
---

# Binary options

Service `binary` (`crates/modules/binary`). The flow of rounds is adapted from the owner's earlier
project `binary-option-and-smart-contract` (no code copied unless its licence allows, OSS-3).
MVP product (EXC-1). Binary options are restricted in many jurisdictions; operators are responsible
for where they run it (README).

## Rounds

| ID | Rule |
|---|---|
| BIN-1 | A binary symbol (`BTC-USDT-1M`, `BTC-USDT-5M`, `ETH-USDT-1M`, …) has an underlying index (MKD-2), a round length (60 s or 300 s), payout rate (default 0.85, EXC-96), min/max stake, max open exposure, and `enabled`. Staff edit them (XAD-20). |
| BIN-2 | Rounds are UTC-aligned: a round `R` opens for bets at `t0`, **locks** at `t0 + length` (open price = index at lock) and **settles** at `t0 + 2·length` (close price = index at settle). Betting on round R+1 runs while R is live. |
| BIN-3 | Lock and settle prices are the first index tick at or after the boundary timestamp and within `PRICE_WINDOW_MS` (a fixed 2000 ms constant of the binary module, not a deploy setting) of it; the event records the tick id (MKD-4). |

## Stakes

| ID | Rule |
|---|---|
| BIN-10 | `placeBinaryOrder { symbol, roundId, side: UP|DOWN, stake, idempotencyKey }` from the member's `binary` wallet: accepted only while the round is open for bets, stake within limits, and the round's exposure limit not exceeded; the stake moves to `binary_pool` in one ledger entry (LED-2 `binary_stake`). |
| BIN-11 | A stake cannot be cancelled after acceptance. |
| BIN-12 | Settlement: close > open → UP wins; close < open → DOWN wins; close == open → every stake is refunded (EXC-96). A winner receives `stake + floor(stake × payout)` from `binary_pool`; losing stakes stay in the pool. Each payout is one ledger entry keyed `binary:<roundId>:<orderId>` (LED-20). |
| BIN-13 | Settlement is idempotent and resumable: a crash mid-round settles the rest on restart; a round is `settled` only when every order has an entry. |
| BIN-14 | If no valid index price exists at lock or settle (MKD-2), the round is `void` and all stakes are refunded. |
| BIN-15 | House exposure: per round and book (PAP-7, EXC-5), |Σ potential UP payouts − Σ potential DOWN payouts| ≤ `max open exposure`; an order that would cross it → `BINARY_EXPOSURE_LIMIT`. Only the orders of the order's book count: a paper stake never offsets, fills or blocks the real book's exposure, nor the other way round. The `binary_pool` balance and its P&L per day are shown in the admin console. |
| BIN-16 | `listBinaryRounds`, `listMyBinaryOrders` (paged, ENG-58..66) and realtime `binary.round` (open/lock/settle with prices) and `binary.order` (member's own results). |
| BIN-17 | Tests: settlement table test covering win/lose/tie/void, rounding (EXC-11), replay of a recorded index file produces the same results (EXC-22), and a ledger property test that the pool + members sum is unchanged by a round. |
| BIN-19 | The job `binary.advance-rounds` (every second, no payload, ENG-588) moves the rounds: it keeps the current and the next round of each enabled symbol created as `scheduled` (one per `opens_at`, `opens_at` = now floored to the round length since the Unix epoch, BIN-2); `scheduled` → `open` at `opens_at` with the symbol's payout rate copied (BIN-18); `open` → `locked` past `locks_at` with `open_price` / `open_tick_id`; `locked` → `settling` past `settles_at` with `close_price` / `close_tick_id`, which settlement (BIN-12, BIN-13) takes to `settled`. A `scheduled` round already past `locks_at` (the scheduler was down) took no order and becomes `void`. Every transition is guarded on the status it leaves, so a repeated or concurrent run changes a round once. A step that fails for one symbol or round (an index read, a write) is logged and skipped: the run still creates, moves and settles the others, then ends with a retry. |
| BIN-20 | Prices come from the index log only (MKD-4): the first tick at or after the boundary, if it is within `PRICE_WINDOW_MS`, prices the round (BIN-3); a first tick after the window → `void` (BIN-14); with no tick yet, the scheduler waits `PRICE_GRACE_MS` (a fixed 2000 ms constant, not a setting) past the window for a late publish, then voids. A rerun or a replay of the same index log therefore locks and settles the same rounds at the same prices (EXC-22). |
| BIN-21 | `placeBinaryOrder` (`POST /v1/binary/orders`, tag `binary`) takes `symbol`, `roundId`, `side` (`UP`, `DOWN`), `stake` (minor units of USDT, digit string, > 0), `idempotencyKey` (1 to 128 printable ASCII characters, unique per member, LED-20) and an optional `book` (`real` default, or `paper`, PAP-7). In one transaction it locks the round row, then refuses with `NOT_FOUND` (no such round, or the round is of another symbol), `ROUND_NOT_OPEN` (409: status not `open`, `now` ≥ `locks_at`, or the symbol disabled), `STAKE_OUT_OF_LIMITS` (422: stake outside the symbol's `min_stake`..`max_stake`) or `BINARY_EXPOSURE_LIMIT` (422, BIN-15); otherwise it stores the order `open` with the round's payout rate, posts one `binary_stake` entry (key `binary:stake:<orderId>`) from the member's `binary` wallet `available` to the `binary_pool` system account (wallet `binary`, same book), and adds the stake and its potential payout to the round's `up_*` / `down_*` totals of the order's book (BIN-15, BIN-18). A short wallet → `INSUFFICIENT_FUNDS` (LED-6). A repeat of the same key with the same order returns the first result with `replayed: true` and writes nothing; with another order → `IDEMPOTENCY_CONFLICT` (409). |
| BIN-22 | The **potential payout** of an order (BIN-15) is what its winner receives (BIN-12): `stake + floor(stake × payout rate)`, computed on the rate copied to the round. The exposure rule compares the round's totals after the order, so an order that brings the imbalance back under the limit is accepted and one that leaves it above is refused, even when it reduces it. |
| BIN-23 | Settlement detail (BIN-12..14): after `binary.advance-rounds` moves the rounds it settles each `settling` round and each `void` round with `open` orders, oldest first. Each order is settled in its own transaction that locks it while `open`, posts its entry and records its result: a winner is `won` with `stake + floor(stake × payout_rate)` (the rate copied on the order, rounded against the member, EXC-11); a tie is `tie` and an order of a `void` round is `void`, both refunded their stake. Each of these posts one `binary_payout` entry keyed `binary:<roundId>:<orderId>` (LED-20) that debits the `binary_pool` system account (wallet `binary`, `available`) and credits the member's `binary` `available`, in the order's book (PAP-7) and the symbol's quote asset, found in the registry whether it is enabled or not: disabling an asset stops new stakes, never the settlement of accepted ones (BIN-13, BIN-14). A loser is `lost` with payout 0 and posts no entry: its stake is already in the pool. A `settling` round becomes `settled` once it has no `open` order; a `void` round stays `void`. A crash or a failed order leaves the rest `open` for the next run, and a replayed key posts nothing, so no order is paid twice (BIN-13). |
| BIN-24 | `listBinaryRounds` (`GET /v1/binary/rounds`, public) pages rounds newest `opens_at` first (`first` ≤ 100, `after`), filtered by `symbol` and `status`; an item is `{ id, symbol, status, opensAt, locksAt, settlesAt, payoutRate, openPrice, openTickId, closePrice, closeTickId, upStake, downStake }` (prices decimal strings without trailing zeros, null until fixed; stakes minor units of the real book's orders only, BIN-15). `listMyBinaryOrders` (`GET /v1/binary/orders`, member) pages the member's orders of one `book` (`real` default, or `paper`) newest first, filtered by `symbol` and `status`; an item is `{ id, symbol, roundId, side, stake, payoutRate, status, payout, book, createdAt, settledAt, roundStatus, locksAt, settlesAt, openPrice, closePrice }` (`payout` is what settlement paid back, null while `open`). |
| BIN-25 | Realtime (XAP-20, sent after the commit; a failed send is logged and a client refetches over REST): every status change of a round (open, lock with the open price, `settling` with the close price, `settled`, `void`) is a frame on the public stream `binary.round.<SYMBOL>` (the symbol code without separators, `binary.round.BTCUSDT1M`), whose data is the `listBinaryRounds` item; these frames are events, never conflated (MKD-21, as trades). Each accepted stake (not a replayed one) sends the same frame for its round, so `upStake` and `downStake` are live while the round takes bets (XUI-8). Frames of concurrent changes may arrive out of order: since a status only moves forward (BIN-19) and a stake cannot be cancelled (BIN-11), a client never moves a round back to an earlier status and never lowers a total. The statuses of rounds and orders (BIN-18) are `BinaryRoundStatus` and `BinaryOrderStatus` of `packages/core` (ENG-104). Each placed order and each settled order sends `binary.order` to its member, data the `listMyBinaryOrders` item plus `seq`: the member's counter (`binary_member_events`) taken in the transaction that changed the order, so the numbers follow the commits and a gap means a missed message (XAP-21). |

## Data

| ID | Rule |
|---|---|
| BIN-18 | Tables `binary_symbols`, `binary_rounds` (status `scheduled`, `open`, `locked`, `settling`, `settled`, `void`; one round per symbol and `opens_at`; the payout rate is copied at open so a staff edit never changes a live round) and `binary_orders` (status `open`, `won`, `lost`, `tie`, `void`; unique per member and `idempotencyKey`; its `book` is `real` or `paper`, LED-1). A round keeps its stake and potential-payout totals per side and book: `up_stake`, `down_stake`, `up_potential`, `down_potential` for the real book and `paper_up_stake`, `paper_down_stake`, `paper_up_potential`, `paper_down_potential` for the paper book (BIN-15). Stakes and payouts are integer minor units of the quote asset (EXC-11). Migrations seed `BTC-USDT-1M`, `BTC-USDT-5M`, `ETH-USDT-1M`, `ETH-USDT-5M` at payout 0.85, stake 1–1 000 USDT, exposure 10 000 USDT. |

## Parity notes

Mainstream exchanges have no Up/Down round product of this shape; binary options follow the owner's earlier
project. Only conventions carry over: UTC times, index price as settlement source, decimal
strings, the same auth and error shapes. Out of scope: the compat API for binary (native only).
