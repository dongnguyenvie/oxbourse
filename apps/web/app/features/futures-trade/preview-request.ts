/**
 * The body of `previewFuturesOrder` (FUT-27) the order form asks for, and the rules that decide
 * whether its answer may be used (FUT-28, XUI-34).
 */
import { ErrorCode } from '@repo/core';
import type { PerpDraft, PerpPositionSide } from './futures-trade-types';

/** The preview's own refusal: not one whole lot is affordable, or the share is 0 % (FUT-27). */
export const NO_AFFORDABLE_SIZE = 'NO_AFFORDABLE_SIZE';

/** How the size was asked: a typed quantity, or a share of the available margin (FUT-28). */
export type SizeIntent = { mode: 'quantity' } | { mode: 'percent'; percent: number };

/** The preview request the draft stands for (the shape of `PreviewFuturesOrderRequest`). */
export interface PreviewBody {
  symbol: string;
  side: 'BUY' | 'SELL';
  type: PerpDraft['kind'];
  leverage: number;
  quantity?: string;
  quantityPercent?: number;
  reduceOnly?: boolean;
  positionSide?: PerpPositionSide;
  timeInForce?: PerpDraft['tif'];
  price?: string;
  stopPrice?: string;
  workingType?: PerpDraft['workingType'];
  takeProfitPrice?: string;
  stopLossPrice?: string;
}

/**
 * The hedge side an order trades (RSK-53): a buy opens long and closes short, a sell the other way.
 */
function hedgeSide(draft: Pick<PerpDraft, 'side' | 'intent'>): PerpPositionSide {
  const long = draft.side === 'BUY' ? draft.intent === 'OPEN' : draft.intent === 'CLOSE';
  return long ? 'LONG' : 'SHORT';
}

/**
 * The preview body of a draft, or `null` while it cannot be quoted: no size yet, or a price the
 * order needs is still empty. The server checks everything else (ticks, steps, filters); this only
 * avoids a request that is certain to be a syntax error.
 */
export function previewBody(
  symbol: string,
  draft: PerpDraft,
  hedge: boolean,
  size: SizeIntent,
): PreviewBody | null {
  const limit = draft.kind === 'LIMIT' || draft.kind === 'STOP_LIMIT';
  const stop = draft.kind === 'STOP_MARKET' || draft.kind === 'STOP_LIMIT';
  const quantity = draft.quantity.trim();
  if (size.mode === 'quantity' && quantity === '') return null;
  if (limit && draft.price.trim() === '') return null;
  if (stop && draft.stopPrice.trim() === '') return null;
  if (!Number.isInteger(draft.leverage) || draft.leverage < 1) return null;
  const tp = draft.takeProfit.trim();
  const sl = draft.stopLoss.trim();
  return {
    symbol,
    side: draft.side,
    type: draft.kind,
    leverage: draft.leverage,
    ...(size.mode === 'percent'
      ? { quantityPercent: Math.max(0, Math.min(100, Math.round(size.percent))) }
      : { quantity }),
    ...(hedge ? { positionSide: hedgeSide(draft) } : { reduceOnly: draft.reduceOnly }),
    ...(limit ? { timeInForce: draft.tif, price: draft.price.trim() } : {}),
    ...(stop ? { stopPrice: draft.stopPrice.trim(), workingType: draft.workingType } : {}),
    ...(tp !== '' ? { takeProfitPrice: tp } : {}),
    ...(sl !== '' ? { stopLossPrice: sl } : {}),
  };
}

/** The identity of a quote: the complete body plus what the quote also depends on (XUI-34). */
export function previewKey(body: PreviewBody, context: string): string {
  return JSON.stringify([body, context]);
}

/** The refusals the form has its own text for (`futuresTrade.errors`, FUT-27), else a generic one. */
const REFUSALS: readonly string[] = [
  ErrorCode.INSUFFICIENT_MARGIN,
  ErrorCode.LEVERAGE_TOO_HIGH,
  ErrorCode.REDUCE_ONLY_REJECTED,
  ErrorCode.NO_MARK_PRICE,
  ErrorCode.MARKET_HALTED,
  ErrorCode.MARKET_REDUCE_ONLY,
  ErrorCode.INVALID_TICK,
  ErrorCode.INVALID_LOT,
  ErrorCode.MIN_NOTIONAL,
  ErrorCode.PRICE_BAND,
  ErrorCode.WOULD_IMMEDIATELY_TRIGGER,
  NO_AFFORDABLE_SIZE,
];

/** The key under `futuresTrade.form.refusals` of a preview's `refusalCode`. */
export function refusalKey(code: string | null | undefined): string {
  return REFUSALS.find((c) => c === code) ?? 'unknown';
}

/** The quote the form shows, as the server answered it. */
export interface QuoteView {
  eligible: boolean;
  refusalCode?: string | null;
  admittedQuantity: string;
}

/** Whether a quote of exactly the current draft is in hand and says the order may be sent. */
export function maySubmit(state: {
  status: 'idle' | 'loading' | 'ready' | 'failed';
  quoteKey: string | null;
  currentKey: string | null;
  quote: QuoteView | null;
}): boolean {
  const { quote } = state;
  return (
    state.status === 'ready' &&
    quote !== null &&
    state.currentKey !== null &&
    state.quoteKey === state.currentKey &&
    quote.eligible &&
    /[1-9]/.test(quote.admittedQuantity)
  );
}
