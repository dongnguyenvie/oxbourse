import { decimalsOf, floorToStep, notionalOf, parseScaled, pow10 } from '~/features/spot-trade';
import type { PerpDraft, PerpIssue, PerpMarket, SettleFunds } from './futures-trade-types';

/** The price an order is valued at: its own limit price, else the mark, else the last price. */
export function referencePrice(draft: PerpDraft, market: PerpMarket): string | null {
  if (draft.kind === 'LIMIT') return draft.price.trim() === '' ? null : draft.price.trim();
  return market.markPrice ?? market.lastPrice;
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
 * XUI-5 / XUI-7, FUT-3: the checks the form makes before it sends, from the market's filters, the
 * leverage cap and the futures wallet. The API checks the same again; this only saves a round trip.
 * All arithmetic is on scaled integers.
 */
export function draftIssue(
  draft: PerpDraft,
  market: PerpMarket,
  funds: SettleFunds | null,
): PerpIssue | null {
  if (!Number.isInteger(draft.leverage) || draft.leverage < 1 || draft.leverage > market.maxLeverage) {
    return 'LEVERAGE_OFF';
  }
  if (draft.kind === 'LIMIT') {
    if (draft.price.trim() === '') return 'PRICE_REQUIRED';
    const tickScale = decimalsOf(market.tickSize);
    const price = parseScaled(draft.price, tickScale);
    const tick = parseScaled(market.tickSize, tickScale)!;
    if (price === null || price <= 0n || price % tick !== 0n) return 'TICK_OFF';
  }
  if (draft.quantity.trim() === '') return 'QUANTITY_REQUIRED';
  const stepScale = decimalsOf(market.stepSize);
  const qty = parseScaled(draft.quantity, stepScale);
  const step = parseScaled(market.stepSize, stepScale)!;
  if (qty === null || qty <= 0n || qty % step !== 0n) return 'LOT_OFF';
  const price = referencePrice(draft, market);
  const notional = price ? notionalOf(price, draft.quantity) : null;
  if (notional !== null) {
    const scale = Math.max(decimalsOf(notional), decimalsOf(market.minNotional));
    if (parseScaled(notional, scale)! < parseScaled(market.minNotional, scale)!) return 'BELOW_MINIMUM';
  }
  // A reduce-only order never takes new margin (FUT-4).
  if (!draft.reduceOnly) {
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
