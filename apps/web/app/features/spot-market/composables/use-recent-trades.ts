import { onScopeDispose, shallowRef, watch, type Ref } from 'vue';
import { listRecentTrades } from '~/core/api/__generated__/member/marketdata/marketdata';
import { useRealtimeEvent, useRealtimeStream } from '~/core/api/realtime';
import { createFrameThrottle } from '~/shared/utils/frame-throttle';
import { scaleCount } from '../decimal';
import type { MarketScale, TradeFrame, TradeRow } from '../spot-market-types';
import { MAX_TRADES, mergeTrades } from '../trade-list';

/**
 * XUI-4 / XUI-8 / XUI-31 / XUI-32: recent trades of a symbol, newest first: the `listRecentTrades`
 * snapshot, then `trades.<symbol>`, added in batches at most once per throttle interval. A `gap`
 * frame (MKD-21: trades dropped for a slow client) and a reconnect read the snapshot again; the
 * list stays on screen meanwhile. A failed read leaves the live rows.
 */
export function useRecentTrades(symbol: Ref<string>, scale: Ref<MarketScale>) {
  const trades = shallowRef<TradeRow[]>([]);
  let arrived: TradeRow[] = [];
  let stopListening: (() => void)[] = [];
  let generation = 0;
  const throttle = createFrameThrottle(() => {
    trades.value = mergeTrades(trades.value, arrived);
    arrived = [];
  });

  function row(frame: TradeFrame): TradeRow {
    return {
      id: frame.id,
      price: scaleCount(frame.price, scale.value.tickSize),
      qty: scaleCount(frame.qty, scale.value.lotSize),
      takerSide: frame.side,
    };
  }

  async function load() {
    const mine = generation;
    try {
      const out = await listRecentTrades({ symbol: symbol.value });
      if (mine !== generation) return;
      trades.value = mergeTrades(trades.value, (out.trades as TradeFrame[]).map(row));
    } catch {
      // The stream still fills the list; the next reconnect reads again.
    }
  }

  function stop() {
    generation += 1;
    stopListening.forEach((off) => off());
    stopListening = [];
    throttle.cancel();
    arrived = [];
  }

  function start() {
    stop();
    trades.value = [];
    const stream = `trades.${symbol.value}`;
    stopListening = [
      useRealtimeStream<TradeFrame>(stream, onFrame, () => void load()),
      useRealtimeEvent('gap', (event) => {
        if ((event.data as { stream?: string } | undefined)?.stream === stream) void load();
      }),
    ];
    void load();
  }

  function onFrame(frame: TradeFrame) {
    arrived.push(row(frame));
    // A hidden tab draws no frames: keep only what the list can show.
    if (arrived.length > MAX_TRADES * 2) arrived = arrived.slice(-MAX_TRADES);
    throttle.schedule();
  }

  // The scale arrives with the market list: rows scaled before it are read again.
  watch([symbol, () => scale.value.tickSize, () => scale.value.lotSize], start, { immediate: true });
  onScopeDispose(stop);

  return { trades };
}
