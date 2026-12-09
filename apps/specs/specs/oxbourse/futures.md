---
title: Futures and risk
description: USDT-M perpetual futures v1 (one-way, isolated) and v2 (cross, hedge, ADL, risk tiers), mark price, margin, liquidation, funding, insurance fund.
order: 36
prefixes: [FUT, RSK]
covers: 'Perp symbols, order types, TP/SL, reduce-only, positions, mark price, margin and leverage, liquidation, funding, insurance fund, v2 cross/hedge/ADL/tiers'
---

# Futures and risk

Matching reuses the spot engine (`crates/engines/matching`) on perp symbols; risk lives in
`crates/engines/risk` (pure) and service `risk`. Margin and liquidation ideas from lfest-rs
(MIT/Apache) and nautilus_trader (LGPL: ideas only, OSS-3).

## Contracts and orders (v1)

| ID | Rule |
|---|---|
| FUT-1 | USDT-margined linear perpetuals (`BTC-USDT-PERP`), settle asset USDT, contract size 1 base unit, tick and lot per symbol, max leverage per symbol (default 20×; v2 tiers RSK-50). |
| FUT-2 | v1 position mode is **one-way** (one net position per member and symbol) and margin mode **isolated** (each position has its own margin from the `futures` wallet). |
| FUT-3 | Order types: `LIMIT`, `MARKET`, `STOP_MARKET`, `STOP_LIMIT` (trigger on mark or last price, member's choice), plus `TAKE_PROFIT` / `STOP_LOSS` attached to a position or an order, and `reduceOnly` on any order. |
| FUT-4 | A reduce-only order never increases a position; at trigger it is resized down to the current position or cancelled if the position is flat. |
| FUT-5 | Order margin = notional / leverage + taker fee, held at placement (LED-10); an order that would leave the position above its leverage → `INSUFFICIENT_MARGIN`. |
| FUT-6 | Stop and TP/SL triggers are evaluated by the risk service on each mark/last tick and submitted to matching as commands carrying the trigger tick (EXC-22). |
| FUT-7 | Trigger conditions: `STOP_*` buy and `STOP_LOSS` buy (closing a short) fire when the watched price is at or above the stop price, their sells at or below; `TAKE_PROFIT` sell (closing a long) at or above, buy at or below. One tick fires every armed order of its working type whose condition holds, in order id order; a fired order is submitted with its own order id as a `MARKET` (`STOP_MARKET`, TP/SL) or `LIMIT` (`STOP_LIMIT`, its limit price and time in force) order, message id `trigger:<symbol>:<mark\|last>:<tick seq>:<orderId>` (EXC-21), so a risk replay adds no second command. Perp symbols run on the matching service under engine name `perp` (`cmd.perp.<shard>`, SPT-23). Pure code: `oxb_engine_risk::TriggerBook`. |
| FUT-8 | TP/SL are always reduce-only market orders; `closePosition` (a conditional market order only) closes the whole position at trigger. A TP/SL on the position, or on an order (armed by that order's first fill, dropped if it ends unfilled), forms a group of at most one take-profit and one stop-loss: when one fires, the other is cancelled (one-cancels-other), and an armed group goes when the position goes flat. |
| FUT-9 | Gateway admission (`oxb_engine_risk::admit_order`): a reduce-only, TP/SL or `closePosition` order on a flat position or one on its own side → `REDUCE_ONLY_REJECTED` (not for a TP/SL attached to an order); a reduce-only `LIMIT` / `MARKET` is resized down to the position; a conditional order whose condition already holds at the last tick of its working type → `WOULD_IMMEDIATELY_TRIGGER`; then the order margin of RSK-7 (reduce-only: the taker fee only) is held, conditional orders included. |
| FUT-10 | Within one tick, a reduce-only order is sized to the position less the reduce-only orders fired before it on that tick (FUT-4). After a position change, the member's resting reduce-only orders are kept oldest first while they fit in the closing side of the position; one on the opening side or past that size is cancelled (`oxb_engine_risk::reduce_only_excess`). |

## Native operations (v1)

| ID | Rule |
|---|---|
| FUT-11 | Native operations, tag `futures` (`oxb_mod_futures`, XAP-1): `listFuturesMarkets`, `placeFuturesOrder`, `getFuturesOrder`, `cancelFuturesOrder`, `cancelAllFuturesOrders`, `listFuturesOpenOrders`, `listFuturesOrderHistory`, `listFuturesMyTrades`, `listFuturesPositions`, `setFuturesLeverage`, `adjustFuturesMargin`, `listFuturesFundingRates` under `/v1/futures`. A perp market (`futures_markets`, symbols `<BASE><SETTLE>PERP` such as `BTCUSDTPERP`, A-Z0-9) has a tick size, a step size (one contract = one base unit, FUT-1), a minimum notional, a price band, maker and taker fees, a slippage cap, its v1 bracket (max leverage, MMR, RSK-6) and a status: `trading`, `reduce_only` (RSK-22: an order that may open → `MARKET_REDUCE_ONLY`) or `halted` (cancels only, `MARKET_HALTED`). The filters of SPT-3 apply (`INVALID_TICK`, `INVALID_LOT`, `MIN_NOTIONAL`, `PRICE_BAND` around the newest mark, else the last price). v1 seeds `BTCUSDTPERP` (tick 0.1, step 0.001) and `ETHUSDTPERP` (tick 0.01, step 0.01), settle USDT, min notional 5, fees 2 / 5 bps, 20× / MMR 0.5 %. |
| FUT-12 | `placeFuturesOrder { symbol, side, type: LIMIT \| MARKET, timeInForce?, price?, quantity, reduceOnly?, clientOrderId? }` with `Idempotency-Key` (XAP-2). A `MARKET` order goes to the engine as an IOC limit at its slippage cap: the reference (newest mark, else last price; none → `NO_MARK_PRICE`) moved by the band and the slippage cap against the order, a buy rounded up, a sell down, to a tick; its margin is held at that price (RSK-7). In one transaction, under the row lock of the member's position on the symbol: the admission of FUT-9 against the position and the free collateral (the `available` of the futures wallet, RSK-12), the `pending` order row (its quantity the admitted one) and a hold of the order margin in the futures wallet, reference `futures:order:<id>` (LED-10); then the place command on `cmd.perp.<shard>` and the answer of XAP-5. Order ids come from one sequence below `LIQUIDATION_ORDER_BIT` (RSK-24). Perp symbols take the shard `ENGINE_SHARDS` gives them, on the `perp` engine of that shard (FUT-6), and are opened with zero engine fee rates (FUT-13 charges the fee). Stop, stop-limit and TP/SL orders (FUT-3, FUT-7, FUT-8) need the risk service's trigger book and are not taken yet. |
| FUT-13 | Settlement (`oxb_mod_futures::app::Projector`, one per shard in the `api` process, like SPT-13): each record of `evt.perp.<shard>` is applied once in order, in one transaction with its cursor. Per fill side of a member order: the position takes the fill (RSK-4, RSK-5); the fee is ⌈notional × maker or taker bps⌉ in the settle asset; the reduction releases ⌊margin × closed / size⌋ of the margin (all of it on a full close or a flip, and what is left when the position goes flat) to `available`; a realized profit comes from the symbol's `pnl:<SYMBOL>` system account, a realized loss goes to it from the released margin, then the margin that stays, then the insurance fund `insurance:<ASSET>`; the opening lots take ⌈their notional at the fill price / the order's leverage⌉ plus the fee from the order's hold (at most what it has left) into the position margin, and the fee is paid from the margin, the fund paying any part it cannot. Each side posts one balanced `trade` entry (futures wallet, real book), key `perp:<shard>:<seq>:<event>:<maker\|taker>` (LED-20), taking hold parts by LED-13; an order that ends (filled, cancelled, expired, rejected) releases what its hold has left. A fill of an order the gateway did not place (a liquidation order, RSK-24) is settled by the risk service (RSK-25), not here. |
| FUT-14 | `listFuturesPositions` gives each open position (and a flat one still holding margin): direction, quantity, entry price (entry value / size, RSK-4), mark price (newest mark, else last price), notional, unrealized PnL, margin, leverage, maintenance margin, margin ratio (RSK-3), liquidation price (RSK-13), realized PnL. `listFuturesMyTrades` gives each fill from the member's side with its fee and realized PnL in the settle asset. |
| FUT-15 | A member's position row on a symbol is created flat on first use, at the default leverage 10× (the market's max when lower), and keeps the member's leverage while flat. |
| FUT-16 | `setFuturesLeverage { symbol, leverage }` (RSK-10) and `adjustFuturesMargin { type: ADD \| REMOVE, amount }` on `/futures/positions/{symbol}/margin` (RSK-10, RSK-11; a flat position → `NO_POSITION`) take an `Idempotency-Key` (XAP-2): the change is recorded once per key with the position update and its ledger `transfer` between the member's futures `available` and `locked` (key `futures:margin:<member>:<key>`) in one transaction; a repeat returns the position as it is now, another change under the key → `IDEMPOTENCY_CONFLICT`. Open orders keep the margin they hold (re-holding them at the new leverage is the risk service's, RSK-10). |
| FUT-17 | Private streams (XAP-20, XAP-21): every order change, fill and position change of a member goes out on `orders`, `trades` and `positions` frames to the member's sockets, each carrying `seq`, the member's next private message number taken in the transaction that made the change (`futures_stream_seqs`), and sent after its commit; a client that sees a gap refetches over REST. The frames are `FuturesOrderUpdate`, `FuturesTradeUpdate` and `FuturesPositionUpdate` of the realtime catalog. |

## Mark price, PnL and margin

| ID | Rule |
|---|---|
| RSK-1 | Mark price = index + EMA(basis, 60 s), basis = mid of the book − index, clamped to ± `MARK_BASIS_CAP_BPS` (default 50 bps) of index. Published every 250 ms (MKD-20 `mark.<symbol>`). |
| RSK-8 | Mark mechanics (`oxb_engine_risk::MarkPricer`, feed `oxb_app::mark`): one step per symbol at every multiple of 250 ms of the UTC epoch, on the newest index tick (MKD-5) no older than `MARK_INDEX_MAX_AGE_MS` (default 1 s; none → no mark that step, the EMA held). The index is converted to the symbol's ticks (half away from zero) and all mark math is integer ticks, the EMA held in 10⁻⁹ tick. Basis sample = reference − index clamped to ± cap, cap = index × `MARK_BASIS_CAP_BPS` / 10 000 floored; reference = mid of a two-sided uncrossed book, else the last trade, else no sample (EMA held). EMA over `MARK_EMA_WINDOW_MS` (60 s): N = window / step, the first sample seeds it, each next moves it by 2 / (N + 1) of the difference (floor). Mark = index + EMA clamped to ± cap of the step's index, truncated toward the index to a whole tick, so the mark never leaves the band. Each mark tick is appended to `evt.mark_<symbol>.0` (id `mark.<SYMBOL>.<atMs>`, EXC-26) with the basis EMA, so a restart restores the EMA and liquidation and funding replay on the recorded marks (RSK-23), then published on `mark.<symbol>` (MKD-25). |
| RSK-2 | Unrealized PnL = size × (mark − entry) for long, size × (entry − mark) for short; realized PnL is posted to the ledger on each reduction. |
| RSK-3 | Maintenance margin = notional at mark × MMR (default 0.5 %, v2 by tier). Margin ratio = maintenance margin / (position margin + unrealized PnL). |
| RSK-4 | A position holds its **entry value** (Σ price × size of the opening fills in settle minor units, exact); entry price = entry value / size, for display and formulas only. A partial reduction removes entry value × closed / size, rounded up for a long and down for a short (against the member, EXC-11); a full close removes the rest, so realized PnL over a position's life equals its exact cash flows and sums to zero across members once a symbol is flat. |
| RSK-5 | One-way netting (FUT-2): a fill in the position's direction adds size and entry value; an opposite fill closes first and any size left opens the other direction at the fill price (a flip), realizing PnL on the closed part only. |
| RSK-6 | Margin brackets per symbol: ascending notional caps (the last unbounded), each with a max leverage (non-increasing) and an MMR (non-decreasing), and MMR × max leverage < 100 % in every bracket. Maintenance margin = ⌈notional × MMR − offset⌉ of the notional's bracket, the offset (Σ cap below × MMR step) keeping it continuous at an edge. v1 symbols have one bracket (max leverage, default MMR 0.5 %); more brackets are RSK-50. |
| RSK-7 | Order margin (FUT-5) = ⌈notional of the opening lots / leverage⌉ + ⌈taker fee on the whole order⌉ at the order price (a market or stop-market order: its slippage cap, SPT-2). Opening lots: all of the order when the position is flat or on its side, else what is left once the position is closed; none for reduce-only. Refused with `INSUFFICIENT_MARGIN` when it exceeds free collateral, or when the position it would leave falls in a bracket whose max leverage is below the member's leverage. |
| RSK-10 | `setLeverage { symbol, leverage }` (1× up to the max of the bracket of the notional at mark, else `LEVERAGE_TOO_HIGH`) is refused on a liquidatable position (margin ratio ≥ 1). Lowering it tops the isolated margin up to ⌈entry value / new leverage⌉ from free collateral (`INSUFFICIENT_MARGIN` if short); raising it keeps the margin. Open orders' held margin is recomputed at the new leverage by the risk service. `addMargin` / `removeMargin` on an open isolated position only. |
| RSK-11 | `removeMargin` takes at most margin + min(unrealized PnL, 0) − ⌈notional at mark / leverage⌉, never below zero: unrealized profit is not released and what stays covers the initial margin, so the ratio stays below 1 (RSK-6). `addMargin` takes at most the free collateral. |
| RSK-12 | Transfers out of the futures wallet (LED-30) take only free collateral: wallet balance − order margins − position margins. |
| RSK-13 | Liquidation price (isolated): for a long the highest tick at which the margin ratio is ≥ 1, for a short the lowest, found on the exact integer test of RSK-3 (brackets included); closed form for one bracket: long (entry value − margin) / (size × (1 − MMR)), short (entry value + margin) / (size × (1 + MMR)). Bankruptcy price (equity zero): long ⌈(entry value − margin) / size⌉, short ⌊(entry value + margin) / size⌋ in ticks. A long with margin ≥ entry value has neither. Every division rounds against the member (EXC-11). |

### Worked margin examples

`BTC-USDT-PERP`, one bracket 20× / MMR 0.5 %, taker fee 0.10 %; a long or short of 1 BTC opened
at 50,000 at 10× (entry value 50,000, isolated margin 5,000).

| Case | Computation | Result |
|---|---|---|
| Order margin, buy 1 BTC limit 50,000 at 10×, flat (RSK-7) | 50,000 / 10 + 50,000 × 0.10 % | 5,050 held |
| Buy 1.5 BTC at 50,000 at 10× against a 1 BTC short (RSK-7) | 0.5 opens: 25,000 / 10 + 75,000 × 0.10 % | 2,575 held |
| Maintenance margin at mark 50,000 (RSK-3) | 50,000 × 0.5 % | 250 |
| Long liquidation price, tick 0.1 (RSK-13) | 45,000 / 0.995 = 45,226.13…; at 45,226.1 equity 226.1 ≤ MM 226.1305 | 45,226.1 |
| Short liquidation price (RSK-13) | 55,000 / 1.005 = 54,726.36…; at 54,726.4 equity 273.6 ≤ MM 273.632 | 54,726.4 |
| Bankruptcy price, long / short (RSK-13) | (50,000 ∓ 5,000) / 1 | 45,000 / 55,000 |
| Long with margin 6,000, mark 49,000 (RSK-11) | 6,000 − 1,000 − 4,900 | 100 removable |
| Long with margin 6,000, mark 51,000 (RSK-11) | 6,000 + 0 − 5,100 (profit not released) | 900 removable |
| Long 10× → 5× (RSK-10) | ⌈50,000 / 5⌉ − 5,000 | 5,000 added from free collateral |
| Long 10× → 20×, then remove at mark 50,000 (RSK-10, RSK-11) | margin stays 5,000; 5,000 − 2,500 | 2,500 removable |
| Free collateral (RSK-12) | 20,000 balance − 5,050 order margin − 5,000 position margin | 9,950 |
| Brackets ≤ 50,000: 20× / 0.5 %, ≤ 250,000: 10× / 1 %, above: 5× / 2.5 % (RSK-6) | offsets 0, 250, 4,000; MM at 100,000 = 1,000 − 250 | 750 (250 on both sides of 50,000) |

## Liquidation

| ID | Rule |
|---|---|
| RSK-20 | A position whose margin ratio ≥ 1 at mark is **liquidated**: its open orders on that symbol are cancelled, then the position is closed by IOC orders at the bankruptcy price into the book, partially first (RSK-24), flagged `liquidation`. |
| RSK-21 | A liquidation fee (default 0.5 % of notional) and any remaining margin above bankruptcy go to the **insurance fund** (`insurance:USDT`); a fill worse than bankruptcy is covered by the fund. |
| RSK-22 | If the insurance fund cannot cover a loss, v1 pauses the symbol (`reduce-only` mode for all) and alerts staff; v2 uses ADL (RSK-52). |
| RSK-23 | Liquidation is deterministic: given the same mark ticks and book, the same positions are liquidated in the same order (largest margin ratio first). Replay-tested. |
| RSK-24 | Liquidation stages (`oxb_engine_risk::Liquidator`, on mark ticks only): a position liquidatable with no liquidation order working starts an episode with a **partial** close of ⌈size × `LIQ_PARTIAL_BPS` / 10 000⌉ lots (default 5 000 = 50 %; skipped when that is the whole size), an IOC `LIMIT` at the bankruptcy price (RSK-13) on the closing side. Once matching ends that order, the next mark tick that still finds the position liquidatable sends a **full** close of the whole size, IOC at the bankruptcy price; after a full stage, each further one is a `MARKET` close (slippage cap, SPT-2). Every stage first cancels the member's conditional orders (FUT-6) and appends `CancelAll` for the member, then the close (message ids `liq:<symbol>:<mark seq>:<orderId>:cancel` and `liq:<symbol>:<mark seq>:<orderId>`, EXC-21). A tick that finds the position flat or below ratio 1 ends the episode. Order ids of liquidation orders have bit 63 set (`LIQUIDATION_ORDER_BIT`, the `liquidation` flag; gateway ids stay below 2⁶³) and come from a sequence in the risk snapshot. Order within a tick: margin ratio descending (equity ≤ 0 first), then member id (RSK-23). |
| RSK-25 | Settlement of a liquidation fill (`oxb_engine_risk::settle_liquidation_fill`), postings in this order, each one amount from one account to another: realized profit counterparties → position margin, or realized loss position margin → counterparties; the fill's trading fee position margin → `fees`; what the margin cannot pay of the loss or the trading fee, `insurance:<asset>` → counterparties / `fees`. A fill that closes the position then moves the liquidation fee (⌈notional at the fill price × `LIQ_FEE_BPS` / 10 000⌉, default 50 bps, capped at what is left) and the rest of the margin to the fund, margin zero. A fill that leaves size (a partial stage or an IOC remainder) pays no liquidation fee and keeps what is left as the position's margin, so a partial at a price better than bankruptcy lowers the ratio. One journal entry of kind `liquidation` per fill, keyed `liquidation:<symbol>:<tradeId>:<member>` (LED-20). |
| RSK-26 | Conservation: the postings of RSK-25 sum to zero by construction (LED-3), and the fund's change per fill is liquidation fee + remainder − covers. A cover the fund does not hold is a **shortfall**: the fund (a system account, LED-6) goes below zero, the entry still posts, and RSK-22 applies (`ShortfallPolicy::PauseReduceOnly` in v1; v2 adds ADL there, RSK-52). |
| RSK-27 | Liquidation parameters per symbol: `LIQ_FEE_BPS` (default 50) and `LIQ_PARTIAL_BPS` (default 5 000; 0 or ≥ 10 000 turns the partial stage off). |

## Funding

| ID | Rule |
|---|---|
| RSK-30 | Funding every 8 h at 00:00, 08:00, 16:00 UTC. Rate = clamp(premium index average over the interval + clamp(interest 0.01 % − premium, ±0.05 %), ±0.75 %); premium = (mark − index) / index sampled each minute. |
| RSK-31 | Payment = position notional at mark × rate; longs pay shorts when rate > 0. A payer pays ⌈notional × \|rate\|⌉ out of its isolated margin (at most that margin), a receiver gets ⌊notional × \|rate\|⌋ into it (EXC-11). Each funding time of a symbol is one event `funding.<SYMBOL>.<fundingTime>` on `evt.funding_<symbol>.0` (EXC-26), stored once, which the ledger-writer posts as one `funding` entry per position (key `<engine>:<shard>:<seq>:<index>`, LED-20; reference `funding:<symbol>:<fundingTime>:<positionId>`, the position id being the member id in one-way mode), payers first, between the member's `futures` / `locked` account (the isolated margin) and `insurance:<asset>`, which keeps the payers' rounding and covers a payer's shortfall; no index price → funding skipped and recorded. |
| RSK-32 | `fundingRates { symbol }` history and the next rate estimate are public: `listFuturesFundingRates { symbol, first }` serves the newest funding events of `evt.funding_<symbol>.0` (rate, mark, skip reason) and the next funding time (FUT-11). |
| RSK-33 | Funding mechanics (`oxb_engine_risk::PremiumSampler`, feed `oxb_app::funding`): the feed follows each symbol's mark log (`evt.mark_<symbol>.0`, RSK-8) in order, so funding replays on the recorded marks (RSK-23). Rates and premiums are integers of 10⁻⁸ (`FUNDING_INTEREST` 0.01 %, `FUNDING_INTEREST_CLAMP` ± 0.05 %, `FUNDING_RATE_CAP` ± 0.75 %); a sample = (mark − index) / index of the mark tick at each whole minute (`FUNDING_SAMPLE_MS`) in [previous funding time, funding time), truncated toward zero; the average = Σ / count, truncated toward zero. At a funding time the interval closes on the mark tick at exactly that time: none (no fresh index, RSK-8) → skipped `noMark`, no sample → skipped `noSamples`, else the rate pays the open positions as held then (RSK-31). An interval opens at a symbol's first mark tick; a restart resumes after its newest funding event, rereading the mark log from the event's `markSeq` (the closing tick is also the next interval's first sample). The risk service adds each payment to its position's margin once, after the event is first stored. The next rate estimate (RSK-32) is the rate of the samples so far. |

## Tests

| ID | Rule |
|---|---|
| RSK-40 | Table tests for PnL, margin, liquidation price and funding against hand-computed cases; property tests that Σ realized PnL + fees + funding + insurance flows = 0 per symbol; a crash-replay test of the risk engine (EXC-22). |

## v2

| ID | Rule |
|---|---|
| RSK-50 | Risk-limit tiers: per symbol, notional brackets with max leverage and MMR; a position moves tier as notional grows, and an order that would exceed the member's tier leverage is rejected. |
| RSK-51 | Cross margin: all cross positions share the futures wallet balance; margin ratio is computed on the account; liquidation closes the position with the worst ratio first until the account is safe. |
| RSK-52 | ADL: when the insurance fund cannot cover a bankrupt position, opposite profitable positions ranked by (PnL % × leverage) are reduced at bankruptcy price; members see their ADL rank quintile. |
| RSK-53 | Hedge mode: a member may hold one long and one short position per symbol; orders carry `positionSide`; reduce-only applies per side. |

## Parity notes

Matches: USDT-M linear perps, one-way and hedge mode (`positionSide`), isolated / cross margin,
order types `LIMIT`, `MARKET`, `STOP`, `STOP_MARKET`, `TAKE_PROFIT`, `TAKE_PROFIT_MARKET`,
params `reduceOnly`, `closePosition`, `stopPrice`, `workingType` (`MARK_PRICE` / `CONTRACT_PRICE`),
leverage brackets with maintenance margin rates (RSK-50), mark price from index + basis, funding
every 8 h with the premium-index + interest formula and clamps (RSK-30), liquidation at bankruptcy
price with insurance fund and ADL ranking (RSK-20..22, RSK-52). Changes: v1 ships one-way +
isolated only; ADL in v2. Out of scope: coin-M, trailing stop, multi-assets mode, portfolio margin,
price protection beyond the price band.
