import { listCandles } from '~/core/api/__generated__/member/marketdata/marketdata';
import { CANDLE_HISTORY_COUNT, CANDLE_INTERVAL_MS } from './chart-types';
import type { CandleInterval, CandleKind, ChartCandle } from './chart-types';

/** The last `CANDLE_HISTORY_COUNT` candles up to and including the one open now (MKD-11). */
export async function fetchCandleHistory(
  symbol: string,
  interval: CandleInterval,
  kind: CandleKind,
): Promise<ChartCandle[]> {
  const step = CANDLE_INTERVAL_MS[interval];
  const to = (Math.floor(Date.now() / step) + 1) * step;
  const out = await listCandles({ symbol, interval, kind, from: to - CANDLE_HISTORY_COUNT * step, to });
  return out.candles;
}

/** The `candles.<symbol>.<interval>` stream of MKD-20. */
export function candleStreamName(symbol: string, interval: CandleInterval): string {
  return `candles.${symbol}.${interval}`;
}

/** A stream frame's `data` as a candle, or `null` when it is not one (the shape is that of REST). */
export function toChartCandle(data: unknown): ChartCandle | null {
  const c = data as Partial<ChartCandle> | null;
  if (!c || ![c.time, c.open, c.high, c.low, c.close].every((n) => typeof n === 'number')) return null;
  return { time: c.time!, open: c.open!, high: c.high!, low: c.low!, close: c.close!, volume: c.volume ?? 0 };
}
