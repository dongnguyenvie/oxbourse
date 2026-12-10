import { onScopeDispose, ref, watch, type Ref } from 'vue';
import { useRealtimeStream } from '~/core/api/realtime';
import type { TickerFrame } from '../spot-market-types';

/**
 * XUI-4 / XUI-8: the last price of a symbol from `ticker.<symbol>` (MKD-25). `last` is `null`
 * until the first frame; the caller falls back to the REST market's `lastPrice` meanwhile.
 */
export function useTicker(symbol: Ref<string>) {
  const last = ref<string | null>(null);
  const change24hPct = ref<string | null>(null);
  let stopListening: (() => void) | null = null;

  function start() {
    stopListening?.();
    last.value = null;
    change24hPct.value = null;
    stopListening = useRealtimeStream<TickerFrame>(`ticker.${symbol.value}`, (frame) => {
      last.value = frame.last ?? last.value;
      change24hPct.value = frame.change24hPct ?? change24hPct.value;
    });
  }

  watch(symbol, start, { immediate: true });
  onScopeDispose(() => {
    stopListening?.();
  });

  return { last, change24hPct };
}
