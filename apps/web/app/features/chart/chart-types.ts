/** Candle intervals of MKD-10 (`candles` and the candle streams). */
export const CANDLE_INTERVALS = ['1m', '5m', '15m', '1h', '4h', '1d'] as const;
/** `15s` is not in the switcher: only the binary chart asks for it (XUI-3). */
export type CandleInterval = '15s' | (typeof CANDLE_INTERVALS)[number];

export const CANDLE_INTERVAL_MS: Record<CandleInterval, number> = {
  '15s': 15_000,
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

/** A vertical line at a moment of time (UTC seconds), such as a round's settle time (XUI-3). */
export interface ChartMarker {
  time: number;
  label: string;
}

/** History loaded per view, under the 1500 candles a `candles` window may hold (MKD-11). */
export const CANDLE_HISTORY_COUNT = 500;

/** The live stream of one kind of candle: each kind has its own (MKD-20, MKD-25). */
export function candleStreamName(symbol: string, interval: CandleInterval, kind: CandleKind): string {
  return kind === 'index' ? `candles.index.${symbol}.${interval}` : `candles.${symbol}.${interval}`;
}
