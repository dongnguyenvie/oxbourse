import { onScopeDispose, ref, watch } from 'vue';
import { useRealtimeStream } from '~/core/api/realtime';
import { errorFailure } from '~/core/api/api-errors';
import type { ApiFailure } from '~/core/api/api-errors';
import { candleStreamName, fetchCandleHistory, toChartCandle } from '../chart-api';
import { isFrameOfKind } from '../chart-types';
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
 * interval or kind loads that history again and moves the stream subscription; a reconnect
 * refetches the history, since the stream does not replay what it missed (MKD-21 conflates).
 * Frames that arrive while history loads are held and applied after it, so none is lost.
 */
export function useCandleFeed(source: CandleFeedSource, handlers: CandleFeedHandlers) {
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);
  let generation = 0;
  let stopStream: (() => void) | null = null;
  let held: ChartCandle[] | null = null;
  let lastTime = 0;

  function apply(candle: ChartCandle) {
    // The chart rejects a candle older than its last one; a stale frame is dropped.
    if (candle.time < lastTime) return;
    lastTime = candle.time;
    handlers.onCandle(candle);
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
      const history = await fetchCandleHistory(symbol, interval, kind);
      if (mine !== generation) return;
      lastTime = history.length ? history[history.length - 1]!.time : 0;
      handlers.onHistory(history);
    } catch (error) {
      if (mine !== generation) return;
      failure.value = errorFailure(error);
    } finally {
      if (mine === generation) {
        const queued = held ?? [];
        held = null;
        queued.forEach(apply);
        loading.value = false;
      }
    }
  }

  watch(
    () => [source.symbol(), source.interval(), source.kind()] as const,
    ([symbol, interval]) => {
      stopStream?.();
      stopStream = useRealtimeStream(
        candleStreamName(symbol, interval),
        (data) => {
          const candle = toChartCandle(data);
          if (!candle || !isFrameOfKind(candle, source.kind())) return;
          if (held) held.push(candle);
          else apply(candle);
        },
        () => void refresh(),
      );
      void refresh();
    },
    { immediate: true },
  );

  onScopeDispose(() => {
    generation += 1;
    stopStream?.();
    stopStream = null;
  });

  return { loading, failure, refresh };
}
