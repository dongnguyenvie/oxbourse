import { computed, onScopeDispose, ref, shallowRef, watch, type Ref } from 'vue';
import { subscribeStreams, useRealtimeEvent } from '~/core/api/realtime';
import { scaleCount } from '../decimal';
import { applyDiff, applySnapshot, emptyBook, groupedLevels, type BookState } from '../depth-sync';
import type { BookRow, DepthDiff, DepthSnapshot, MarketScale } from '../spot-market-types';

const LEVELS = 20;

export interface UseDepthBookOptions {
  symbol: Ref<string>;
  scale: Ref<MarketScale>;
  /** Grouping step in ticks, 1 = every level. */
  groupTicks: Ref<number>;
  /** Fetches the top-of-book snapshot (MKD-12); called on start, on a gap and after a reconnect. */
  loadSnapshot: (symbol: string) => Promise<DepthSnapshot>;
}

function toRows(levels: [bigint, bigint][], scale: MarketScale): BookRow[] {
  let running = 0n;
  const cumulative = levels.map(([price, qty]) => {
    running += qty;
    return { price, qty, running };
  });
  const max = running === 0n ? 1n : running;
  return cumulative.map((l) => ({
    price: scaleCount(l.price, scale.tickSize),
    qty: scaleCount(l.qty, scale.lotSize),
    total: scaleCount(l.running, scale.lotSize),
    depth: Number((l.running * 10_000n) / max) / 10_000,
  }));
}

/**
 * XUI-4 / XUI-8: the live order book. Subscribes to `depth.<symbol>`, buffers diffs until the
 * snapshot arrives, applies them per MKD-12 and resyncs on a gap or after a reconnect.
 */
export function useDepthBook(options: UseDepthBookOptions) {
  const { symbol, scale, groupTicks, loadSnapshot } = options;
  const book = shallowRef<BookState>(emptyBook());
  const version = ref(0);
  const ready = ref(false);
  const failed = ref(false);
  let buffer: DepthDiff[] = [];
  let loading = false;
  let unsubscribe: (() => void) | null = null;
  let stopListening: (() => void) | null = null;

  async function resync() {
    if (loading) return;
    loading = true;
    ready.value = false;
    failed.value = false;
    buffer = [];
    const forSymbol = symbol.value;
    try {
      const snapshot = await loadSnapshot(forSymbol);
      if (forSymbol !== symbol.value) return;
      const fresh = emptyBook();
      applySnapshot(fresh, snapshot);
      const pending = buffer;
      buffer = [];
      loading = false;
      let gap = false;
      for (const diff of pending) {
        if (applyDiff(fresh, diff) === 'gap') {
          gap = true;
          break;
        }
      }
      book.value = fresh;
      version.value += 1;
      ready.value = true;
      if (gap) void resync();
    } catch {
      // The panel shows its retry state; the next diff or reconnect also resyncs.
      failed.value = true;
    } finally {
      loading = false;
    }
  }

  function start() {
    unsubscribe?.();
    stopListening?.();
    unsubscribe = subscribeStreams([`depth.${symbol.value}`]);
    // The frame type is the stream name (MKD-20), so the listener follows the symbol.
    stopListening = useRealtimeEvent(
      `depth.${symbol.value}`,
      (event) => onDiff(event.data as DepthDiff),
      () => void resync(),
    );
    book.value = emptyBook();
    version.value += 1;
    void resync();
  }

  function onDiff(diff: DepthDiff) {
    if (!ready.value) {
      buffer.push(diff);
      return;
    }
    const result = applyDiff(book.value, diff);
    if (result === 'gap') void resync();
    else if (result === 'applied') version.value += 1;
  }

  watch(symbol, start, { immediate: true });
  onScopeDispose(() => {
    unsubscribe?.();
    stopListening?.();
  });

  const bids = computed(() => {
    void version.value;
    return toRows(groupedLevels(book.value.bids, true, BigInt(groupTicks.value), LEVELS), scale.value);
  });
  /** Asks best first (lowest price first). */
  const asks = computed(() => {
    void version.value;
    return toRows(groupedLevels(book.value.asks, false, BigInt(groupTicks.value), LEVELS), scale.value);
  });

  return { bids, asks, ready, failed, resync };
}
