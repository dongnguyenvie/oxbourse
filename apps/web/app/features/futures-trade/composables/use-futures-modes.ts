import { ref, watch, type Ref } from 'vue';
import {
  getFuturesMarginType,
  getFuturesPositionMode,
  setFuturesMarginType,
  setFuturesPositionMode,
} from '~/core/api/__generated__/member/futures/futures';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { useSessionStore } from '~/core/session/session-store';
import type { PerpMarginType } from '../futures-trade-types';

/**
 * XUI-22: the member's margin type on the screen's symbol (RSK-51, `getFuturesMarginType` /
 * `setFuturesMarginType`) and position mode for every perp market (RSK-53,
 * `getFuturesPositionMode` / `setFuturesPositionMode`). Neither change moves money, so neither
 * takes an `Idempotency-Key`; both are refused while the member holds a position or an open order
 * (`MARGIN_TYPE_LOCKED`, `VALIDATION_FAILED`) and the refusal shows as the failure.
 */
export function useFuturesModes(symbol: Ref<string>) {
  const session = useSessionStore();
  const marginType = ref<PerpMarginType | null>(null);
  const hedge = ref<boolean | null>(null);
  const saving = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    if (session.status !== 'signedIn') return;
    const asked = symbol.value;
    try {
      const [margin, mode] = await Promise.all([
        getFuturesMarginType({ symbol: asked }),
        getFuturesPositionMode(),
      ]);
      if (asked !== symbol.value) return;
      marginType.value = margin.marginType;
      hedge.value = mode.dualSidePosition;
      failure.value = null;
    } catch (e) {
      failure.value = errorFailure(e);
    }
  }

  async function save(call: () => Promise<void>): Promise<ApiFailure | null> {
    failure.value = null;
    saving.value = true;
    try {
      await call();
      return null;
    } catch (e) {
      failure.value = errorFailure(e);
      return failure.value;
    } finally {
      saving.value = false;
    }
  }

  const setMarginType = (next: PerpMarginType) =>
    save(async () => {
      const { position } = await setFuturesMarginType({ symbol: symbol.value, marginType: next });
      marginType.value = position.marginType;
    });

  const setHedge = (next: boolean) =>
    save(async () => {
      const mode = await setFuturesPositionMode({ dualSidePosition: next });
      hedge.value = mode.dualSidePosition;
    });

  watch(symbol, () => {
    marginType.value = null;
    void refresh();
  });

  return { marginType, hedge, saving, failure, refresh, setMarginType, setHedge };
}

export type FuturesModesState = ReturnType<typeof useFuturesModes>;
