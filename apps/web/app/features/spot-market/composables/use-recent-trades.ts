import { onScopeDispose, shallowRef, watch, type Ref } from 'vue';
import { useRealtimeStream } from '~/core/api/realtime';
import { createFrameThrottle } from '~/shared/utils/frame-throttle';
import { scaleCount } from '../decimal';
import type { MarketScale, TradeFrame, TradeRow } from '../spot-market-types';
import { MAX_TRADES, mergeTrades } from '../trade-list';

/**
 * XUI-4 / XUI-8 / XUI-31: recent trades of a symbol from `trades.<symbol>`, newest first, added in
 * batches at most once per throttle interval. A `gap` frame (MKD-21: trades dropped for a slow
 * client) and a reconnect only mean some rows may be missing: the list stays on screen (there is no
 * public recent-trades read to fill them in).
 */
export function useRecentTrades(symbol: Ref<string>, scale: Ref<MarketScale>) {
  const trades = shallowRef<TradeRow[]>([]);
  let arrived: TradeRow[] = [];
  let stopListening: (() => void) | null = null;
  const throttle = createFrameThrottle(() => {
    trades.value = mergeTrades(trades.value, arrived);
    arrived = [];
  });

  function start() {
    stopListening?.();
    throttle.cancel();
    arrived = [];
    trades.value = [];
    stopListening = useRealtimeStream<TradeFrame>(`trades.${symbol.value}`, onFrame);
  }

  function onFrame(frame: TradeFrame) {
    arrived.push({
      id: frame.id,
      price: scaleCount(frame.price, scale.value.tickSize),
      qty: scaleCount(frame.qty, scale.value.lotSize),
      takerSide: frame.side,
    });
    // A hidden tab draws no frames: keep only what the list can show.
    if (arrived.length > MAX_TRADES * 2) arrived = arrived.slice(-MAX_TRADES);
    throttle.schedule();
  }

  watch(symbol, start, { immediate: true });
  onScopeDispose(() => {
    stopListening?.();
    throttle.cancel();
  });

  return { trades };
}
