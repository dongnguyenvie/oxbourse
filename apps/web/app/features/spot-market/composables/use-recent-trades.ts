import { onScopeDispose, ref, watch, type Ref } from 'vue';
import { subscribeStreams, useRealtimeEvent } from '~/core/api/realtime';
import { scaleCount } from '../decimal';
import type { MarketScale, TradeFrame, TradeRow } from '../spot-market-types';

const MAX_TRADES = 50;

/**
 * XUI-4 / XUI-8: recent trades of a symbol from `trades.<symbol>`, newest first. A `gap` frame
 * (MKD-21: trades dropped for a slow client) only means older rows may be missing.
 */
export function useRecentTrades(symbol: Ref<string>, scale: Ref<MarketScale>) {
  const trades = ref<TradeRow[]>([]);
  let unsubscribe: (() => void) | null = null;
  let stopListening: (() => void) | null = null;

  function start() {
    unsubscribe?.();
    stopListening?.();
    trades.value = [];
    unsubscribe = subscribeStreams([`trades.${symbol.value}`]);
    stopListening = useRealtimeEvent(`trades.${symbol.value}`, (event) => {
      const frame = event.data as TradeFrame;
      if (trades.value.some((t) => t.id === frame.id)) return;
      const row: TradeRow = {
        id: frame.id,
        price: scaleCount(frame.price, scale.value.tickSize),
        qty: scaleCount(frame.qty, scale.value.lotSize),
        takerSide: frame.takerSide,
      };
      trades.value = [row, ...trades.value].slice(0, MAX_TRADES);
    });
  }

  watch(symbol, start, { immediate: true });
  onScopeDispose(() => {
    unsubscribe?.();
    stopListening?.();
  });

  return { trades };
}
