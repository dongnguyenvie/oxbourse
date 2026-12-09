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

## Mark price, PnL and margin

| ID | Rule |
|---|---|
| RSK-1 | Mark price = index + EMA(basis, 60 s), basis = mid of the book − index, clamped to ± `MARK_BASIS_CAP_BPS` (default 50 bps) of index. Published every 250 ms (MKD-20 `mark.<symbol>`). |
| RSK-6 | Mark mechanics (`oxb_engine_risk::MarkPricer`, feed `oxb_app::mark`): one step per symbol at every multiple of 250 ms of the UTC epoch, on the newest index tick (MKD-5) no older than `MARK_INDEX_MAX_AGE_MS` (default 1 s; none → no mark that step, the EMA held). The index is converted to the symbol's ticks (half away from zero) and all mark math is integer ticks, the EMA held in 10⁻⁹ tick. Basis sample = reference − index clamped to ± cap, cap = index × `MARK_BASIS_CAP_BPS` / 10 000 floored; reference = mid of a two-sided uncrossed book, else the last trade, else no sample (EMA held). EMA over `MARK_EMA_WINDOW_MS` (60 s): N = window / step, the first sample seeds it, each next moves it by 2 / (N + 1) of the difference (floor). Mark = index + EMA clamped to ± cap of the step's index, truncated toward the index to a whole tick, so the mark never leaves the band. Each mark tick is appended to `evt.mark_<symbol>.0` (id `mark.<SYMBOL>.<atMs>`, EXC-26) with the basis EMA, so a restart restores the EMA and liquidation and funding replay on the recorded marks (RSK-23), then published on `mark.<symbol>` (MKD-23). |
| RSK-2 | Unrealized PnL = size × (mark − entry) for long, size × (entry − mark) for short; realized PnL is posted to the ledger on each reduction. |
| RSK-3 | Maintenance margin = notional at mark × MMR (default 0.5 %, v2 by tier). Margin ratio = maintenance margin / (position margin + unrealized PnL). |
| RSK-4 | A position holds its **entry value** (Σ price × size of the opening fills in settle minor units, exact); entry price = entry value / size, for display and formulas only. A partial reduction removes entry value × closed / size, rounded up for a long and down for a short (against the member, EXC-11); a full close removes the rest, so realized PnL over a position's life equals its exact cash flows and sums to zero across members once a symbol is flat. |
| RSK-5 | One-way netting (FUT-2): a fill in the position's direction adds size and entry value; an opposite fill closes first and any size left opens the other direction at the fill price (a flip), realizing PnL on the closed part only. |
| RSK-10 | `setLeverage { symbol, leverage }` is allowed while it keeps margin ratio < 1; `addMargin` / `removeMargin` on an isolated position; remove only down to initial margin. |
| RSK-12 | Transfers out of the futures wallet (LED-30) take only free collateral: wallet balance − order margins − position margins. |

## Liquidation

| ID | Rule |
|---|---|
| RSK-20 | A position whose margin ratio ≥ 1 at mark is **liquidated**: its open orders on that symbol are cancelled, then the position is closed by an IOC order at the bankruptcy price into the book, flagged `liquidation`. |
| RSK-21 | A liquidation fee (default 0.5 % of notional) and any remaining margin above bankruptcy go to the **insurance fund** (`insurance:USDT`); a fill worse than bankruptcy is covered by the fund. |
| RSK-22 | If the insurance fund cannot cover a loss, v1 pauses the symbol (`reduce-only` mode for all) and alerts staff; v2 uses ADL (RSK-52). |
| RSK-23 | Liquidation is deterministic: given the same mark ticks and book, the same positions are liquidated in the same order (largest margin ratio first). Replay-tested. |

## Funding

| ID | Rule |
|---|---|
| RSK-30 | Funding every 8 h at 00:00, 08:00, 16:00 UTC. Rate = clamp(premium index average over the interval + clamp(interest 0.01 % − premium, ±0.05 %), ±0.75 %); premium = (mark − index) / index sampled each minute. |
| RSK-31 | Payment = position notional at mark × rate; longs pay shorts when rate > 0. Posted as one ledger entry per position, keyed `funding:<symbol>:<timestamp>:<positionId>`; no index price → funding skipped and recorded. |
| RSK-32 | `fundingRates { symbol }` history and the next rate estimate are public. |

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
