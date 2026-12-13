import { ref, watch } from 'vue';
import { listMyBinaryOrders } from '~/core/api/__generated__/member/binary/binary';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { useRealtimeEvent } from '~/core/api/realtime';
import { followRound } from '../binary-merge';
import type { BinaryBook, BinaryOrderRow, BinaryRoundRow } from '../binary-types';

const PAGE = 20;

/** The `binary.order` frame: the `listMyBinaryOrders` item plus the member's counter (XAP-21). */
type OrderEvent = BinaryOrderRow & { seq?: number };

const byCreatedDesc = (a: BinaryOrderRow, b: BinaryOrderRow) =>
  Date.parse(b.createdAt) - Date.parse(a.createdAt);

/**
 * XUI-3: the member's binary orders of the active book, newest first. Placed and settled orders
 * arrive on `binary.order` (BIN-25); a gap in `seq` or a reconnect refetches (XAP-21). `onChange`
 * runs after every frame of this book, so the balance can follow the result. `rounds` are the
 * screen's live rounds: their lock and settle frames fill the round status and prices of the
 * orders, since no `binary.order` is sent at lock (BIN-25, XUI-26).
 */
export function useBinaryOrders(
  book: () => BinaryBook,
  onChange?: () => void,
  rounds?: () => BinaryRoundRow[],
) {
  const orders = ref<BinaryOrderRow[]>([]);
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);
  let generation = 0;
  let lastSeq: number | null = null;

  async function refresh() {
    const mine = ++generation;
    loading.value = true;
    failure.value = null;
    try {
      const page = await listMyBinaryOrders({ book: book(), first: PAGE });
      if (mine !== generation) return;
      orders.value = follow(page.data ?? []);
    } catch (e) {
      if (mine !== generation) return;
      failure.value = errorFailure(e);
    } finally {
      if (mine === generation) loading.value = false;
    }
  }

  /** Brings the orders up to the live rounds; leaves the list as is when nothing moved. */
  function follow(list: BinaryOrderRow[]): BinaryOrderRow[] {
    const live = rounds?.() ?? [];
    if (!live.length) return list;
    let changed = false;
    const next = list.map((order) => {
      const round = live.find((r) => r.id === order.roundId);
      const followed = round ? followRound(order, round) : order;
      if (followed !== order) changed = true;
      return followed;
    });
    return changed ? next : list;
  }

  /** Puts a locally known order (the answer of `placeBinaryOrder`) into the list. */
  function upsert(order: BinaryOrderRow) {
    const next = orders.value.filter((o) => o.id !== order.id);
    next.push(order);
    orders.value = follow(next.sort(byCreatedDesc).slice(0, PAGE));
  }

  useRealtimeEvent(
    'binary.order',
    (event) => {
      // `RealtimeEventOf` is `never` while the event types are plain strings: read the frame as is.
      const order = (event as unknown as { data?: OrderEvent }).data;
      if (!order || order.book !== book()) return;
      if (typeof order.seq === 'number') {
        const gap = lastSeq !== null && order.seq > lastSeq + 1;
        lastSeq = Math.max(lastSeq ?? 0, order.seq);
        if (gap) void refresh();
      }
      upsert(order);
      onChange?.();
    },
    () => void refresh(),
  );

  watch(book, () => void refresh(), { immediate: true });
  if (rounds) {
    watch(rounds, () => {
      orders.value = follow(orders.value);
    });
  }

  return { orders, loading, failure, refresh, upsert };
}
