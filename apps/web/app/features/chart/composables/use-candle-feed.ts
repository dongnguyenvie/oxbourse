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
  onHistory: (candles: ChartCandle[], kind: CandleKind) => void;
  /** A live candle: the open one updated, or the next one (the chart's `update`). */
  onCandle: (candle: ChartCandle, kind: CandleKind) => void;
}

/**
 * History plus live candles of one symbol and interval (XUI-2, XUI-8). A change of symbol,
 * interval or kind loads that history again and moves the stream subscription; a reconnect
 * refetches the history, since the stream does not replay what it missed (MKD-21 conflates).
 * Frames that arrive while history loads are held and applied after it, so none is lost.
 * A market view with no trades yet follows the index candles instead (`shownKind`), and loads
 * its own again on the first trade candle.
 */
export function useCandleFeed(source: CandleFeedSource, handlers: CandleFeedHandlers) {
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);
  /** The kind on the chart: the one asked for, or `index` while a market has no trades. */
  const shownKind = ref<CandleKind>(source.kind());
  let generation = 0;
  let stopStream: (() => void) | null = null;
  let stopIndexStream: (() => void) | null = null;
  let held: { kind: CandleKind; candle: ChartCandle }[] | null = null;
  let lastTime = 0;

  function apply(kind: CandleKind, candle: ChartCandle) {
    if (kind !== shownKind.value) {
      // The first trade of a market that showed the index: load its own candles.
      if (kind === 'market' && source.kind() === 'market') void refresh();
      return;
    }
    // The chart rejects a candle older than its last one; a stale frame is dropped.
    if (candle.time < lastTime) return;
    lastTime = candle.time;
    handlers.onCandle(candle, kind);
  }

  function subscribe(kind: CandleKind, onReconnect?: () => void) {
    const symbol = source.symbol();
    const interval = source.interval();
    return useRealtimeStream(
      candleStreamName(symbol, interval, kind),
      (data) => {
        const candle = toChartCandle(data);
        if (!candle) return;
        if (held) held.push({ kind, candle });
        else apply(kind, candle);
      },
      onReconnect,
    );
  }

  function stopStreams() {
    stopStream?.();
    stopIndexStream?.();
    stopStream = null;
    stopIndexStream = null;
  }

  /** The index stream runs beside the market one only while the index stands in for it. */
  function followIndex(follow: boolean) {
    if (follow) stopIndexStream ??= subscribe('index');
    else {
      stopIndexStream?.();
      stopIndexStream = null;
    }
  }

  async function refresh() {
    const mine = ++generation;
    const symbol = source.symbol();
    const interval = source.interval();
    const kind = source.kind();
    loading.value = true;
    failure.value = null;
    held = [];
    try {
      const history = await loadCandleHistory(kind, (k) => fetchCandleHistory(symbol, interval, k));
      if (mine !== generation) return;
      shownKind.value = history.kind;
      followIndex(history.kind !== kind);
      lastTime = history.candles.length ? history.candles[history.candles.length - 1]!.time : 0;
      handlers.onHistory(history.candles, history.kind);
    } catch (error) {
      if (mine !== generation) return;
      failure.value = errorFailure(error);
    } finally {
      if (mine === generation) {
        const queued = held ?? [];
        held = null;
        loading.value = false;
        // A held trade candle the loaded history missed is picked up by the next trade frame.
        queued.filter((f) => f.kind === shownKind.value).forEach((f) => apply(f.kind, f.candle));
      }
    }
  }

  watch(
    () => [source.symbol(), source.interval(), source.kind()] as const,
    ([, , kind]) => {
      stopStreams();
      shownKind.value = kind;
      stopStream = subscribe(kind, () => void refresh());
      void refresh();
    },
    { immediate: true },
  );

  onScopeDispose(() => {
    generation += 1;
    stopStreams();
  });

  return { loading, failure, refresh, shownKind };
}
