import { onMounted, onScopeDispose, ref } from 'vue';
import { useRealtimeEvent } from '~/core/api/realtime';
import { listFuturesPositions } from '~/core/api/__generated__/member/futures/futures';
import type { FuturesPosition } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { useSessionStore } from '~/core/session/session-store';

/** Mark prices move on the engine's time; the table catches up at this rhythm while the page is open. */
const POLL_MS = 5000;

/**
 * XUI-14: the member's open positions (FUT-14), with mark price, unrealized PnL, margin ratio and
 * liquidation price (RSK-13) as the API computes them. Reloads on the private `positions` frame
 * (FUT-17), after a reconnect and every few seconds. A flat position (no quantity) is not listed.
 */
export function useFuturesPositions() {
  const session = useSessionStore();
  const positions = ref<FuturesPosition[]>([]);
  const loaded = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    if (session.status !== 'signedIn') return;
    try {
      const page = await listFuturesPositions();
      positions.value = (page.data ?? []).filter((p) => p.direction !== 'FLAT');
      loaded.value = true;
      failure.value = null;
    } catch (e) {
      failure.value = errorFailure(e);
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
    'positions',
    () => void refresh(),
    () => void refresh(),
  );

  return { positions, loaded, failure, refresh };
}

export type FuturesPositionsState = ReturnType<typeof useFuturesPositions>;
