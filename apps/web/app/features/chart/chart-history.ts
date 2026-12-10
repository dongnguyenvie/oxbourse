import type { CandleKind, ChartCandle } from './chart-types';

export interface CandleHistory {
  /** The kind the candles are: what was asked for, or `index` in its place. */
  kind: CandleKind;
  candles: ChartCandle[];
}

/**
 * XUI-2: a spot market that has not traded has no market candles (a fresh deployment, a new
 * listing), so its chart shows the index candles of the symbol until the first trade. When the
 * index has none either, the answer stays the empty market history.
 */
export async function loadCandleHistory(
  kind: CandleKind,
  load: (kind: CandleKind) => Promise<ChartCandle[]>,
): Promise<CandleHistory> {
  const candles = await load(kind);
  if (kind !== 'market' || candles.length) return { kind, candles };
  const index = await load('index');
  return index.length ? { kind: 'index', candles: index } : { kind, candles };
}
