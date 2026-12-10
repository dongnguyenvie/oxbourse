import { computed, onScopeDispose, shallowRef, watch, type Ref } from 'vue';
import { fromDisplay, toDisplay } from '@repo/core';
import { useRealtimeStream } from '~/core/api/realtime';
import { createFrameThrottle } from '~/shared/utils/frame-throttle';
import { BOOK_ROWS, createLadderBuilder, emptyLadder } from '../book-ladder';
import { decimalsOf } from '../decimal';
import { groupedLevels } from '../depth-sync';
import { createLiveBook } from '../live-book';
import type { DepthDiff, DepthSnapshot, MarketScale } from '../spot-market-types';

export interface UseDepthBookOptions {
  symbol: Ref<string>;
  scale: Ref<MarketScale>;
  /** Grouping step in ticks, 1 = every level. */
  groupTicks: Ref<number>;
  /** Fetches the top-of-book snapshot (MKD-12); called on start, on a gap and after a reconnect. */
  loadSnapshot: (symbol: string) => Promise<DepthSnapshot>;
}

/**
 * XUI-4 / XUI-8 / XUI-31: the live order book. Subscribes to `depth.<symbol>`, keeps the book by
 * MKD-12 (`createLiveBook`) and redraws the fixed ladder at most once per throttle interval.
 */
export function useDepthBook(options: UseDepthBookOptions) {
  const { symbol, scale, groupTicks, loadSnapshot } = options;
  const ladder = shallowRef(emptyLadder());
  /** Best ask minus best bid at the tick's decimals (exact, no float), `null` while a side is empty. */
  const spread = shallowRef<string | null>(null);
  const ready = shallowRef(false);
  const failed = shallowRef(false);
  const builder = createLadderBuilder();
  let stopListening: (() => void) | null = null;

  const throttle = createFrameThrottle(() => {
    const { state } = live;
    const step = BigInt(groupTicks.value);
    const bids = groupedLevels(state.book.bids, true, step, BOOK_ROWS);
    const asks = groupedLevels(state.book.asks, false, step, BOOK_ROWS);
    ladder.value = builder.build(bids, asks, scale.value, performance.now());
    const { tickSize } = scale.value;
    const places = decimalsOf(tickSize);
    const [bid, ask] = [ladder.value.bids[0]?.row, ladder.value.asks.at(-1)?.row];
    spread.value =
      bid && ask ? toDisplay(fromDisplay(ask.price, places) - fromDisplay(bid.price, places), places) : null;
    ready.value = state.ready;
    failed.value = state.failed;
  });
  const live = createLiveBook({ loadSnapshot: () => loadSnapshot(symbol.value), draw: throttle.schedule });

  function start() {
    stopListening?.();
    // The frame type is the stream name (MKD-20), so the listener follows the symbol.
    stopListening = useRealtimeStream<DepthDiff>(
      `depth.${symbol.value}`,
      live.onDiff,
      () => void live.resync(),
    );
    builder.reset();
    void live.reset();
    throttle.flushNow();
  }

  watch(symbol, start, { immediate: true });
  // The member's choice (or the market's sizes arriving) redraws at once, with nothing highlighted.
  watch([groupTicks, computed(() => `${scale.value.tickSize}/${scale.value.lotSize}`)], () => {
    builder.reset();
    throttle.flushNow();
  });
  onScopeDispose(() => {
    stopListening?.();
    throttle.cancel();
  });

  return { ladder, spread, ready, failed, resync: live.resync };
}
