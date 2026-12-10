import { computed, onScopeDispose, watch, type Ref } from 'vue';
import { useRealtimeStream } from '~/core/api/realtime';
import { useThrottledRef } from '~/shared/composables/use-throttled-ref';
import type { MarketScale } from '../spot-market-types';

/** `index.<symbol>` frame data (MKD-25): the price is a decimal string, not a tick count. */
interface IndexFrame {
  price?: string;
}

/**
 * XUI-4: the index price of a symbol from `index.<symbol>`, cut to the market's price decimals;
 * `null` until the first frame. The spot header shows it while the market has no last price.
 */
export function useIndexPrice(symbol: Ref<string>, scale: Ref<MarketScale>) {
  const { value: raw, set, reset } = useThrottledRef<string | null>(null);
  let stopListening: (() => void) | null = null;

  watch(
    symbol,
    (next) => {
      stopListening?.();
      reset(null);
      stopListening = useRealtimeStream<IndexFrame>(`index.${next}`, (frame) => {
        if (frame.price) set(frame.price);
      });
    },
    { immediate: true },
  );
  onScopeDispose(() => {
    stopListening?.();
  });

  return computed(() => {
    if (raw.value === null) return null;
    const places = scale.value.tickSize.split('.')[1]?.length ?? 0;
    const [whole = '', fraction = ''] = raw.value.split('.');
    return places ? `${whole}.${fraction.padEnd(places, '0').slice(0, places)}` : whole;
  });
}
