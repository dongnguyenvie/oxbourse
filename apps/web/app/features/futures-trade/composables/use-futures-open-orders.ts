import { onMounted, onScopeDispose, ref, watch } from 'vue';
import { useRealtimeEvent } from '~/core/api/realtime';
import {
  cancelAllFuturesOrders,
  cancelFuturesOrder,
  listFuturesOpenOrders,
} from '~/core/api/__generated__/member/futures/futures';
import type { FuturesOrder } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { useSessionStore } from '~/core/session/session-store';

const PAGE = 50;
/** Pages a refresh may re-read to cover what "load more" had loaded. */
const MAX_WINDOW_PAGES = 20;
/** Fills and triggers arrive on the engine's time; the list catches up while the page is open. */
const POLL_MS = 5000;

/**
 * XUI-23: the member's open futures orders of one market, untriggered stop and TP/SL orders
 * included (FUT-18), newest first with `loadMore`, and cancel of one or all of them. Reloads on
 * the private `orders` frame (FUT-17), after a reconnect and every few seconds.
 */
export function useFuturesOpenOrders(symbol: () => string) {
  const session = useSessionStore();
  const rows = ref<FuturesOrder[]>([]);
  const cursor = ref<string | null>(null);
  const loaded = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const cancelling = ref<string | null>(null);

  async function fetchPage(asked: string, after?: string) {
    const page = await listFuturesOpenOrders({ first: PAGE, after, symbol: asked });
    return {
      rows: page.data ?? [],
      cursor: page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null,
    };
  }

  async function refresh() {
    if (session.status !== 'signedIn') return;
    const asked = symbol();
    try {
      let out = await fetchPage(asked);
      for (let i = 1; i < MAX_WINDOW_PAGES && out.cursor && out.rows.length < rows.value.length; i++) {
        const next = await fetchPage(asked, out.cursor);
        out = { rows: [...out.rows, ...next.rows], cursor: next.cursor };
      }
      if (asked !== symbol()) return;
      rows.value = out.rows;
      cursor.value = out.cursor;
      loaded.value = true;
      failure.value = null;
    } catch (e) {
      failure.value = errorFailure(e);
    }
  }

  async function loadMore() {
    const asked = symbol();
    if (!cursor.value) return;
    try {
      const next = await fetchPage(asked, cursor.value);
      if (asked !== symbol()) return;
      rows.value = [...rows.value, ...next.rows];
      cursor.value = next.cursor;
    } catch (e) {
      failure.value = errorFailure(e);
    }
  }

  /** `which` is the order id being cancelled, `*` for all; the list reloads either way. */
  async function run(which: string, call: () => Promise<unknown>): Promise<ApiFailure | null> {
    cancelling.value = which;
    try {
      await call();
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      cancelling.value = null;
      await refresh();
    }
  }

  const cancel = (orderId: string) => run(orderId, () => cancelFuturesOrder(orderId));
  const cancelAll = () => run('*', () => cancelAllFuturesOrders({ symbol: symbol() }));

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
  watch(symbol, () => {
    rows.value = [];
    cursor.value = null;
    loaded.value = false;
    void refresh();
  });
  useRealtimeEvent(
    'orders',
    () => void refresh(),
    () => void refresh(),
  );

  return { rows, cursor, loaded, failure, cancelling, refresh, loadMore, cancel, cancelAll };
}

export type FuturesOpenOrdersState = ReturnType<typeof useFuturesOpenOrders>;
