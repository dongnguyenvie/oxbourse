import { computed, onScopeDispose, watch, type Ref } from 'vue';
import { useRealtimeStream } from '~/core/api/realtime';
import { useThrottledRef } from '~/shared/composables/use-throttled-ref';
import { scaleCount } from '../decimal';
import type { MarketScale, TickerFrame } from '../spot-market-types';

/**
 * XUI-4 / XUI-8: the last price of a symbol from `ticker.<symbol>` (MKD-25). The frame carries a
 * tick count; `last` is that count scaled by the market's `tickSize` (XUI-7), so it is a decimal
 * price, `null` until the first frame. The caller falls back to the REST market's `lastPrice`
 * meanwhile.
 */
export function useTicker(symbol: Ref<string>, scale: Ref<MarketScale>) {
  const { value: lastTicks, set, reset } = useThrottledRef<string | null>(null);
  let stopListening: (() => void) | null = null;

  const last = computed(() =>
    lastTicks.value === null ? null : scaleCount(lastTicks.value, scale.value.tickSize),
  );

  function start() {
    stopListening?.();
    reset(null);
    stopListening = useRealtimeStream<TickerFrame>(`ticker.${symbol.value}`, (frame) => {
      if (frame.last) set(frame.last);
    });
  }

  watch(symbol, start, { immediate: true });
  onScopeDispose(() => {
    stopListening?.();
  });

  return { last };
}
