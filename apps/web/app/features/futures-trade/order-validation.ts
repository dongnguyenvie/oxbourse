import { decimalsOf, floorToStep, notionalOf, parseScaled, pow10 } from '~/features/spot-trade';
import type { PerpDraft, PerpIssue, PerpMarket, PerpPositionSide, SettleFunds } from './futures-trade-types';

/**
 * The `positionSide` an order carries (RSK-53): `BOTH` in one-way mode; in hedge mode a buy opens
 * the long side and closes the short one, a sell the other way.
 */
export function positionSideOf(draft: Pick<PerpDraft, 'side' | 'intent'>, hedge: boolean): PerpPositionSide {
  if (!hedge) return 'BOTH';
  const long = draft.side === 'BUY' ? draft.intent === 'OPEN' : draft.intent === 'CLOSE';
  return long ? 'LONG' : 'SHORT';
}

/** Whether the order only reduces a position: reduce-only in one-way mode, a close in hedge mode (FUT-4, RSK-53). */
export function reducesOnly(draft: Pick<PerpDraft, 'reduceOnly' | 'intent'>, hedge: boolean): boolean {
  return hedge ? draft.intent === 'CLOSE' : draft.reduceOnly;
}

/** Whether the order carries its own limit price (`LIMIT`, `STOP_LIMIT`). */
export function hasLimitPrice(draft: Pick<PerpDraft, 'kind'>): boolean {
  return draft.kind === 'LIMIT' || draft.kind === 'STOP_LIMIT';
}

/** Whether the order waits for a trigger (FUT-18). */
export function isStop(draft: Pick<PerpDraft, 'kind'>): boolean {
  return draft.kind === 'STOP_MARKET' || draft.kind === 'STOP_LIMIT';
}

/**
 * The price an order is valued at: its own limit price, a stop-market's stop price, else the mark,
 * else the last price.
 */
export function referencePrice(draft: PerpDraft, market: PerpMarket): string | null {
  const own = (text: string) => (text.trim() === '' ? null : text.trim());
  if (hasLimitPrice(draft)) return own(draft.price);
  if (draft.kind === 'STOP_MARKET') return own(draft.stopPrice);
  return market.markPrice ?? market.lastPrice;
}

/** True when `price` is a positive multiple of the market's tick (scaled integers, XUI-7). */
function onTick(price: string, market: PerpMarket): boolean {
  const tickScale = decimalsOf(market.tickSize);
  const p = parseScaled(price, tickScale);
  const tick = parseScaled(market.tickSize, tickScale)!;
  return p !== null && p > 0n && p % tick === 0n;
}

/** `a` compared with `b` as decimals: -1, 0 or 1; `null` when one does not read. */
function compare(a: string, b: string): number | null {
  const scale = Math.max(decimalsOf(a), decimalsOf(b));
  const x = parseScaled(a, scale);
  const y = parseScaled(b, scale);
  if (x === null || y === null) return null;
  return x === y ? 0 : x > y ? 1 : -1;
}

/**
 * The initial margin an order needs at its leverage (RSK-1), in minor units of the settle asset,
 * rounded up: `notional / leverage`. `null` when the price or the quantity cannot be read. Fees are
 * not included; the API checks the exact amount (FUT-5).
 */
export function marginNeeded(draft: PerpDraft, market: PerpMarket, funds: SettleFunds | null): bigint | null {
  const price = referencePrice(draft, market);
  const notional = price ? notionalOf(price, draft.quantity) : null;
  if (!notional || !funds || draft.leverage < 1) return null;
  const ns = decimalsOf(notional);
  const n = parseScaled(notional, ns)!;
  const lev = BigInt(draft.leverage);
  const den = pow10(ns) * lev;
  return (n * pow10(funds.scale) + den - 1n) / den;
}

/**
 * XUI-5 / XUI-7 / XUI-16, FUT-3: the checks the form makes before it sends, from the market's filters, the
 * leverage cap and the futures wallet. The API checks the same again; this only saves a round trip.
 * All arithmetic is on scaled integers.
 */
export function draftIssue(
  draft: PerpDraft,
  market: PerpMarket,
  funds: SettleFunds | null,
  hedge = false,
): PerpIssue | null {
  if (!Number.isInteger(draft.leverage) || draft.leverage < 1 || draft.leverage > market.maxLeverage) {
    return 'LEVERAGE_OFF';
  }
  if (isStop(draft)) {
    if (draft.stopPrice.trim() === '') return 'STOP_REQUIRED';
    if (!onTick(draft.stopPrice, market)) return 'STOP_TICK_OFF';
  }
  if (hasLimitPrice(draft)) {
    if (draft.price.trim() === '') return 'PRICE_REQUIRED';
    if (!onTick(draft.price, market)) return 'TICK_OFF';
  }
  // Attached TP/SL (FUT-8): on the tick, a buy's take-profit above the reference and its
  // stop-loss below; a sell the other way.
  const reference = referencePrice(draft, market);
  const up = draft.side === 'BUY' ? 1 : -1;
  if (draft.takeProfit.trim() !== '') {
    if (!onTick(draft.takeProfit, market)) return 'TP_TICK_OFF';
    if (reference && compare(draft.takeProfit, reference) !== up) return 'TP_SIDE';
  }
  if (draft.stopLoss.trim() !== '') {
    if (!onTick(draft.stopLoss, market)) return 'SL_TICK_OFF';
    if (reference && compare(draft.stopLoss, reference) !== -up) return 'SL_SIDE';
  }
  if (draft.quantity.trim() === '') return 'QUANTITY_REQUIRED';
  const stepScale = decimalsOf(market.stepSize);
  const qty = parseScaled(draft.quantity, stepScale);
  const step = parseScaled(market.stepSize, stepScale)!;
  if (qty === null || qty <= 0n || qty % step !== 0n) return 'LOT_OFF';
  const notional = reference ? notionalOf(reference, draft.quantity) : null;
  if (notional !== null) {
    const scale = Math.max(decimalsOf(notional), decimalsOf(market.minNotional));
    if (parseScaled(notional, scale)! < parseScaled(market.minNotional, scale)!) return 'BELOW_MINIMUM';
  }
  // A reduce-only order (a close in hedge mode) never takes new margin (FUT-4, RSK-53).
  if (!reducesOnly(draft, hedge)) {
    const need = marginNeeded(draft, market, funds);
    if (need !== null && funds && need > funds.availableMinor) return 'NOT_ENOUGH';
  }
  return null;
}

/**
 * The size a "% of available" slider stop stands for (XUI-5): that share of the futures wallet,
 * times the leverage, over the reference price, rounded down to a whole lot. `null` when it cannot
 * be worked out (no price, no funds).
 */
export function sizeForPercent(
  draft: PerpDraft,
  market: PerpMarket,
  funds: SettleFunds | null,
  percent: number,
): string | null {
  const price = referencePrice(draft, market);
  if (!price || !funds) return null;
  const ps = decimalsOf(price);
  const p = parseScaled(price, ps);
  if (p === null || p <= 0n) return null;
  const pct = BigInt(Math.max(0, Math.min(100, Math.round(percent))));
  const notionalMinor = ((funds.availableMinor * pct) / 100n) * BigInt(draft.leverage);
  const stepScale = decimalsOf(market.stepSize);
  const units = (notionalMinor * pow10(ps + stepScale)) / (p * pow10(funds.scale));
  return floorToStep(units, stepScale, market.stepSize);
}
