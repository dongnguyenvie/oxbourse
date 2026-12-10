import { computed, onScopeDispose, ref, watch, type Ref } from 'vue';
import { useRealtimeEvent, useRealtimeStream } from '~/core/api/realtime';
import { decimalsOf, formatScaled, parseScaled } from '~/features/spot-trade';

/** The part of a `mark.<symbol>` frame the screen reads: the mark in ticks of the perp (MKD-23). */
interface MarkFrame {
  markPrice?: string;
}

/**
 * XUI-8 / XUI-23: what moves on the futures screen without a reload. The mark price from
 * `mark.<symbol>` (ticks, scaled by `tickSize`; `null` until the first frame), and
 * `onAccountChange` on a private `positions` or `orders` frame (FUT-17), which is when the futures
 * wallet changed (a close, a margin change, a fill, a cancel), and after a reconnect.
 */
export function useFuturesLive(symbol: Ref<string>, tickSize: Ref<string>, onAccountChange: () => void) {
  const markTicks = ref<string | null>(null);
  let stop: (() => void) | null = null;

  const markPrice = computed(() => {
    if (markTicks.value === null || !/^\d+$/.test(markTicks.value)) return null;
    const scale = decimalsOf(tickSize.value);
    const tick = parseScaled(tickSize.value, scale);
    return tick === null ? null : formatScaled(BigInt(markTicks.value) * tick, scale);
  });

  watch(
    symbol,
    (next) => {
      stop?.();
      markTicks.value = null;
      stop = useRealtimeStream<MarkFrame>(`mark.${next}`, (frame) => {
        markTicks.value = frame.markPrice ?? markTicks.value;
      });
    },
    { immediate: true },
  );
  onScopeDispose(() => stop?.());

  useRealtimeEvent('positions', onAccountChange, onAccountChange);
  useRealtimeEvent('orders', onAccountChange);

  return { markPrice };
}
