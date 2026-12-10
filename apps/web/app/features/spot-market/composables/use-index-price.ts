import { computed, onScopeDispose, ref, watch, type Ref } from 'vue';
import { useRealtimeStream } from '~/core/api/realtime';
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
  const raw = ref<string | null>(null);
  let stopListening: (() => void) | null = null;

  watch(
    symbol,
    (next) => {
      stopListening?.();
      raw.value = null;
      stopListening = useRealtimeStream<IndexFrame>(`index.${next}`, (frame) => {
        raw.value = frame.price ?? raw.value;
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
