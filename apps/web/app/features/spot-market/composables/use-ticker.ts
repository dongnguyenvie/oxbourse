import { computed, onScopeDispose, ref, watch, type Ref } from 'vue';
import { useRealtimeStream } from '~/core/api/realtime';
import { scaleCount } from '../decimal';
import type { MarketScale, TickerFrame } from '../spot-market-types';

/**
 * XUI-4 / XUI-8: the last price of a symbol from `ticker.<symbol>` (MKD-25). The frame carries a
 * tick count; `last` is that count scaled by the market's `tickSize` (XUI-7), so it is a decimal
 * price, `null` until the first frame. The caller falls back to the REST market's `lastPrice`
 * meanwhile.
 */
export function useTicker(symbol: Ref<string>, scale: Ref<MarketScale>) {
  const lastTicks = ref<string | null>(null);
  const change24hPct = ref<string | null>(null);
  let stopListening: (() => void) | null = null;

  const last = computed(() =>
    lastTicks.value === null ? null : scaleCount(lastTicks.value, scale.value.tickSize),
  );

  function start() {
    stopListening?.();
    lastTicks.value = null;
    change24hPct.value = null;
    stopListening = useRealtimeStream<TickerFrame>(`ticker.${symbol.value}`, (frame) => {
      lastTicks.value = frame.last ?? lastTicks.value;
      change24hPct.value = frame.change24hPct ?? change24hPct.value;
    });
  }

  watch(symbol, start, { immediate: true });
  onScopeDispose(() => {
    stopListening?.();
  });

  return { last, change24hPct };
}
