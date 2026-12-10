/** Candle intervals of MKD-10 (`candles` and the `candles.<symbol>.<interval>` stream). */
export const CANDLE_INTERVALS = ['1m', '5m', '15m', '1h', '4h', '1d'] as const;
export type CandleInterval = (typeof CANDLE_INTERVALS)[number];

export const CANDLE_INTERVAL_MS: Record<CandleInterval, number> = {
  '1m': 60_000,
  '5m': 300_000,
  '15m': 900_000,
  '1h': 3_600_000,
  '4h': 14_400_000,
  '1d': 86_400_000,
};

/** `index` for binary symbols, `market` for spot and perpetual symbols (MKD-11). */
export type CandleKind = 'market' | 'index';

/** One candle as lightweight-charts reads it: `time` in UTC seconds (MKD-11). */
export interface ChartCandle {
  time: number;
  open: number;
  high: number;
  low: number;
  close: number;
  volume: number;
}

/** History loaded per view, under the 1500 candles a `candles` window may hold (MKD-11). */
export const CANDLE_HISTORY_COUNT = 500;

/**
 * Whether a live frame belongs to a chart of `kind`: a symbol with both an index and a spot market
 * gets both on `candles.<symbol>.<interval>`, and an index candle is the one with no volume
 * (MKD-11, MKD-25, XUI-23).
 */
export function isFrameOfKind(candle: Pick<ChartCandle, 'volume'>, kind: CandleKind): boolean {
  return kind === 'index' ? candle.volume === 0 : candle.volume > 0;
}
