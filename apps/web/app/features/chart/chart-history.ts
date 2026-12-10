// XUI-2: what a chart draws. No `~` import, so `node --test` loads it as is.
import type { CandleKind, ChartCandle } from './chart-types.ts';

export interface CandleHistory {
  /** Oldest first. */
  candles: ChartCandle[];
  /** Open times of the candles that come from the market's own trades. */
  traded: Set<number>;
  /** Some candles of a market view come from the index. */
  indexFilled: boolean;
}

/**
 * XUI-2: a market view shows, for every time bucket, the market's own candle where it traded and
 * the symbol's index candle where it did not, so a market with few trades (or none) still has its
 * price history. An index view is the index candles alone.
 */
export async function loadCandleHistory(
  kind: CandleKind,
  load: (kind: CandleKind) => Promise<ChartCandle[]>,
): Promise<CandleHistory> {
  if (kind === 'index') return { candles: await load('index'), traded: new Set(), indexFilled: false };
  const [market, index] = await Promise.all([load('market'), load('index')]);
  const byTime = new Map([...index, ...market].map((candle) => [candle.time, candle]));
  const traded = new Set(market.map((candle) => candle.time));
  return {
    candles: [...byTime.values()].sort((a, b) => a.time - b.time),
    traded,
    indexFilled: byTime.size > traded.size,
  };
}
