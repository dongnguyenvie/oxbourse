import { isOnTick } from '@repo/core';
import {
  compareDecimal,
  decimalsOf,
  floorToStep,
  formatScaled,
  notionalOf,
  parseScaled,
  pow10,
} from './decimal';
import type { AssetFunds, DraftIssue, OrderDraft, TradeMarket } from './spot-trade-types';

/**
 * XUI-4 / XUI-7, SPT-10: the checks the form makes before it sends, from the market's filters.
 * The API checks the same again (INVALID_TICK, INVALID_LOT, MIN_NOTIONAL, PRICE_BAND); this only
 * saves a round trip and points at the field. All arithmetic is on scaled integers.
 */
export function draftIssue(
  draft: OrderDraft,
  market: TradeMarket,
  base: AssetFunds | null,
  quote: AssetFunds | null,
): DraftIssue | null {
  const isLimit = draft.kind === 'LIMIT';
  const buyByQuote = !isLimit && draft.side === 'BUY';
  if (isLimit) {
    const price = parseScaled(draft.price, decimalsOf(market.tickSize));
    if (draft.price.trim() === '') return 'PRICE_REQUIRED';
    // EXC-12: the tick check is core's `isOnTick`.
    if (price === null || !isOnTick(draft.price.trim(), market.tickSize)) return 'TICK_OFF';
  }
  if (buyByQuote) {
    if (draft.quoteQuantity.trim() === '') return 'QUOTE_REQUIRED';
    const scale = quote?.scale ?? decimalsOf(draft.quoteQuantity);
    const amount = parseScaled(draft.quoteQuantity, scale);
    if (amount === null || amount <= 0n) return 'INVALID_QUOTE';
    if (compareDecimal(draft.quoteQuantity, market.minNotional) < 0) return 'BELOW_MINIMUM';
    if (quote && amount > quote.availableMinor) return 'NOT_ENOUGH';
    return null;
  }
  if (draft.quantity.trim() === '') return 'QUANTITY_REQUIRED';
  const stepScale = decimalsOf(market.stepSize);
  const qty = parseScaled(draft.quantity, stepScale);
  const step = parseScaled(market.stepSize, stepScale)!;
  if (qty === null || qty <= 0n || qty % step !== 0n) return 'LOT_OFF';
  if (isLimit) {
    const notional = notionalOf(draft.price, draft.quantity);
    if (notional !== null && compareDecimal(notional, market.minNotional) < 0) return 'BELOW_MINIMUM';
  }
  if (draft.side === 'SELL') {
    if (base && qty * pow10(base.scale) > base.availableMinor * pow10(stepScale)) return 'NOT_ENOUGH';
  } else if (isLimit && quote) {
    // price × qty at (price decimals + step decimals) against the quote available.
    const priceScale = decimalsOf(draft.price.trim());
    const need = parseScaled(draft.price, priceScale)! * qty;
    if (need * pow10(quote.scale) > quote.availableMinor * pow10(priceScale + stepScale)) {
      return 'NOT_ENOUGH';
    }
  }
  return null;
}

/**
 * The size a "% of balance" slider stop stands for (XUI-4): a sell takes a share of the base
 * available, a limit buy a share of the quote available at the typed price, both rounded down to
 * a whole lot. A market buy spends the share of the quote itself. `null` when it cannot be
 * worked out (no price, no balance).
 */
export function sizeForPercent(
  draft: OrderDraft,
  market: TradeMarket,
  base: AssetFunds | null,
  quote: AssetFunds | null,
  percent: number,
): { quantity?: string; quoteQuantity?: string } | null {
  const pct = BigInt(Math.max(0, Math.min(100, Math.round(percent))));
  if (draft.side === 'SELL') {
    if (!base) return null;
    return { quantity: floorToStep((base.availableMinor * pct) / 100n, base.scale, market.stepSize) };
  }
  if (!quote) return null;
  const spend = (quote.availableMinor * pct) / 100n;
  if (draft.kind === 'MARKET') {
    return { quoteQuantity: formatScaled(spend, quote.scale) };
  }
  const priceScale = decimalsOf(draft.price.trim());
  const price = parseScaled(draft.price, priceScale);
  if (price === null || price <= 0n) return null;
  const stepScale = decimalsOf(market.stepSize);
  // qty = spend / price, in step decimals: spend/10^qs ÷ price/10^ps, times 10^stepScale.
  const units = (spend * pow10(priceScale + stepScale)) / (price * pow10(quote.scale));
  return { quantity: floorToStep(units, stepScale, market.stepSize) };
}
