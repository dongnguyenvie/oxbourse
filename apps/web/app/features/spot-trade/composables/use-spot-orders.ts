import { onMounted, onScopeDispose, ref } from 'vue';
import { useRealtimeEvent } from '~/core/api/realtime';
import {
  cancelAllSpotOrders,
  cancelSpotOrder,
  listSpotMyTrades,
  listSpotOpenOrders,
  listSpotOrderHistory,
} from '~/core/api/__generated__/member/spot/spot';
import type { SpotOrder, SpotTrade } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { useSessionStore } from '~/core/session/session-store';

const PAGE = 50;
/** Fills arrive on the engine's time (SPT-13); the lists catch up at this rhythm while the page is open. */
const POLL_MS = 5000;

interface PagedList<T> {
  rows: T[];
  hasMore: boolean;
  cursor: string | null;
}

const empty = <T>(): PagedList<T> => ({ rows: [], hasMore: false, cursor: null });

/**
 * XUI-4: the member's open orders, order history and trades of one market (SPT-8), newest first
 * (first page, then `loadMore`; a refresh re-reads the pages already loaded, XUI-10), cancel of one order or all of them. Reloads on the private
 * `orders` / `trades` frames (XAP-20), after a reconnect and every few seconds, so a fill shows
 * without a reload.
 */
export function useSpotOrders(symbol: () => string) {
  const session = useSessionStore();
  const open = ref<PagedList<SpotOrder>>(empty());
  const history = ref<PagedList<SpotOrder>>(empty());
  const trades = ref<PagedList<SpotTrade>>(empty());
  const loaded = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const cancelling = ref<string | null>(null);

  /** Pages a refresh may re-read to cover what "load more" had loaded (XUI-10). */
  const MAX_WINDOW_PAGES = 20;

  /** Page one, then further pages until the rows cover `window` (the rows shown before), so the poll keeps "load more" pages. */
  async function fetchWindow<T>(call: Parameters<typeof fetchPage<T>>[0], window: number) {
    let out = await fetchPage(call);
    for (let i = 1; i < MAX_WINDOW_PAGES && out.hasMore && out.cursor && out.rows.length < window; i++) {
      const next = await fetchPage(call, out.cursor);
      out = { rows: [...out.rows, ...next.rows], hasMore: next.hasMore, cursor: next.cursor };
    }
    return out;
  }

  async function fetchPage<T>(
    call: (p: { first: number; after?: string; symbol: string }) => Promise<{
      data: T[] | null;
      pageInfo: { hasNextPage: boolean; endCursor?: string | null };
    }>,
    after?: string,
  ): Promise<{ rows: T[]; hasMore: boolean; cursor: string | null }> {
    const page = await call({ first: PAGE, after, symbol: symbol() });
    return {
      rows: page.data ?? [],
      hasMore: page.pageInfo.hasNextPage,
      cursor: page.pageInfo.endCursor ?? null,
    };
  }

  async function refresh() {
    if (session.status !== 'signedIn') return;
    try {
      const [o, h, t] = await Promise.all([
        fetchWindow(listSpotOpenOrders, open.value.rows.length),
        fetchWindow(listSpotOrderHistory, history.value.rows.length),
        fetchWindow(listSpotMyTrades, trades.value.rows.length),
      ]);
      open.value = o;
      history.value = h;
      trades.value = t;
      loaded.value = true;
      failure.value = null;
    } catch (e) {
      failure.value = errorFailure(e);
    }
  }

  async function loadMore(list: 'open' | 'history' | 'trades') {
    try {
      if (list === 'open') await append(open, listSpotOpenOrders);
      else if (list === 'history') await append(history, listSpotOrderHistory);
      else await append(trades, listSpotMyTrades);
    } catch (e) {
      failure.value = errorFailure(e);
    }
  }

  async function append<T>(target: { value: PagedList<T> }, call: Parameters<typeof fetchPage<T>>[0]) {
    if (!target.value.cursor) return;
    const next = await fetchPage(call, target.value.cursor);
    target.value = { rows: [...target.value.rows, ...next.rows], hasMore: next.hasMore, cursor: next.cursor };
  }

  /** Cancels one order (`ORDER_NOT_OPEN` for one that is done already); the lists reload either way. */
  async function cancel(orderId: string): Promise<ApiFailure | null> {
    cancelling.value = orderId;
    try {
      await cancelSpotOrder(orderId);
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      cancelling.value = null;
      await refresh();
    }
  }

  async function cancelAll(): Promise<ApiFailure | null> {
    cancelling.value = '*';
    try {
      await cancelAllSpotOrders({ symbol: symbol() });
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      cancelling.value = null;
      await refresh();
    }
  }

  let timer: ReturnType<typeof setInterval> | null = null;
  onMounted(() => {
    void refresh();
    timer = setInterval(() => {
      if (document.visibilityState === 'visible') void refresh();
    }, POLL_MS);
  });
  onScopeDispose(() => {
    if (timer) clearInterval(timer);
  });
  useRealtimeEvent(
    'orders',
    () => void refresh(),
    () => void refresh(),
  );
  useRealtimeEvent('trades', () => void refresh());

  return { open, history, trades, loaded, failure, cancelling, refresh, loadMore, cancel, cancelAll };
}

export type SpotOrdersState = ReturnType<typeof useSpotOrders>;
