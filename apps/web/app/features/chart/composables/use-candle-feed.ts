import { onScopeDispose, ref, watch } from 'vue';
import { useRealtimeStream } from '~/core/api/realtime';
import { errorFailure } from '~/core/api/api-errors';
import type { ApiFailure } from '~/core/api/api-errors';
import { fetchCandleHistory, toChartCandle } from '../chart-api';
import { loadCandleHistory } from '../chart-history';
import { candleStreamName } from '../chart-types';
import type { CandleInterval, CandleKind, ChartCandle } from '../chart-types';

interface CandleFeedSource {
  symbol: () => string;
  interval: () => CandleInterval;
  kind: () => CandleKind;
}

interface CandleFeedHandlers {
  /** The whole history of the current view, oldest first; replaces what the chart shows. */
  onHistory: (candles: ChartCandle[]) => void;
  /** A live candle: the open one updated, or the next one (the chart's `update`). */
  onCandle: (candle: ChartCandle) => void;
}

/**
 * History plus live candles of one symbol and interval (XUI-2, XUI-8). A change of symbol,
 * interval or kind loads that history again and moves the stream subscriptions; a reconnect
 * refetches the history, since the stream does not replay what it missed (MKD-21 conflates).
 * Frames that arrive while history loads are held and applied after it, so none is lost.
 * A market view follows the index stream too: its candle stands for a time without trades.
 */
export function useCandleFeed(source: CandleFeedSource, handlers: CandleFeedHandlers) {
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);
  /** Some candles on a market chart come from the index (the chart says so). */
  const indexFilled = ref(false);
  let generation = 0;
  let stopStreams: (() => void)[] = [];
  let held: { kind: CandleKind; candle: ChartCandle }[] | null = null;
  let traded = new Set<number>();
  let lastTime = 0;

  function apply(kind: CandleKind, candle: ChartCandle) {
    const fill = source.kind() === 'market' && kind === 'index';
    // A time the market traded in keeps its own candle (XUI-2).
    if (fill && traded.has(candle.time)) return;
    // The chart rejects a candle older than its last one; a stale frame is dropped.
    if (candle.time < lastTime) return;
    lastTime = candle.time;
    if (kind === 'market') traded.add(candle.time);
    if (fill) indexFilled.value = true;
    handlers.onCandle(candle);
  }

  function subscribe(kind: CandleKind, onReconnect?: () => void) {
    return useRealtimeStream(
      candleStreamName(source.symbol(), source.interval(), kind),
      (data) => {
        const candle = toChartCandle(data);
        if (!candle) return;
        if (held) held.push({ kind, candle });
        else apply(kind, candle);
      },
      onReconnect,
    );
  }

  function unsubscribe() {
    stopStreams.forEach((stop) => stop());
    stopStreams = [];
  }

  async function refresh() {
    const mine = ++generation;
    const symbol = source.symbol();
    const interval = source.interval();
    loading.value = true;
    failure.value = null;
    held = [];
    try {
      const history = await loadCandleHistory(source.kind(), (k) => fetchCandleHistory(symbol, interval, k));
      if (mine !== generation) return;
      traded = history.traded;
      indexFilled.value = history.indexFilled;
      lastTime = history.candles.at(-1)?.time ?? 0;
      handlers.onHistory(history.candles);
    } catch (error) {
      if (mine !== generation) return;
      failure.value = errorFailure(error);
    } finally {
      if (mine === generation) {
        const queued = held ?? [];
        held = null;
        loading.value = false;
        queued.forEach((f) => apply(f.kind, f.candle));
      }
    }
  }

  watch(
    () => [source.symbol(), source.interval(), source.kind()] as const,
    ([, , kind]) => {
      unsubscribe();
      traded = new Set();
      lastTime = 0;
      indexFilled.value = false;
      stopStreams = [subscribe(kind, () => void refresh())];
      if (kind === 'market') stopStreams.push(subscribe('index'));
      void refresh();
    },
    { immediate: true },
  );

  onScopeDispose(() => {
    generation += 1;
    unsubscribe();
  });

  return { loading, failure, refresh, indexFilled };
}
