import { onScopeDispose, ref, watch, type Ref } from 'vue';
import { useRealtimeStream } from '~/core/api/realtime';
import { scaleCount } from '../decimal';
import type { MarketScale, TradeFrame, TradeRow } from '../spot-market-types';

const MAX_TRADES = 50;

/**
 * XUI-4 / XUI-8: recent trades of a symbol from `trades.<symbol>`, newest first. A `gap` frame
 * (MKD-21: trades dropped for a slow client) only means older rows may be missing.
 */
export function useRecentTrades(symbol: Ref<string>, scale: Ref<MarketScale>) {
  const trades = ref<TradeRow[]>([]);
  let stopListening: (() => void) | null = null;

  function start() {
    stopListening?.();
    trades.value = [];
    stopListening = useRealtimeStream<TradeFrame>(
      `trades.${symbol.value}`,
      onFrame,
      // XUI-8: after a reconnect the list may miss trades; restart it from the live stream
      // (there is no public recent-trades read to seed it, so older rows are not restored).
      () => {
        trades.value = [];
      },
    );
  }

  function onFrame(frame: TradeFrame) {
    if (trades.value.some((t) => t.id === frame.id)) return;
    const row: TradeRow = {
      id: frame.id,
      price: scaleCount(frame.price, scale.value.tickSize),
      qty: scaleCount(frame.qty, scale.value.lotSize),
      takerSide: frame.side,
    };
    trades.value = [row, ...trades.value].slice(0, MAX_TRADES);
  }

  watch(symbol, start, { immediate: true });
  onScopeDispose(() => {
    stopListening?.();
  });

  return { trades };
}
