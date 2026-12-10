import { computed, onScopeDispose, ref } from 'vue';
import { MARKETS_POLL_MS } from '~/shared/utils/constants';
import { listSpotMarkets } from '~/core/api/__generated__/member/spot/spot';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import type { TradeMarket } from '../spot-trade-types';

/** SPT-10: the spot markets with their filters; `market(symbol)` is `null` until loaded or when unknown. */
export function useSpotMarkets() {
  const markets = ref<TradeMarket[]>([]);
  const loaded = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    failure.value = null;
    try {
      markets.value = (await listSpotMarkets()).markets ?? [];
      loaded.value = true;
    } catch (e) {
      failure.value = errorFailure(e);
    }
  }

  // The 24h figures have no stream: the list reads them again while the page is open.
  if (import.meta.client) {
    const timer = setInterval(() => {
      if (loaded.value) void refresh();
    }, MARKETS_POLL_MS);
    onScopeDispose(() => clearInterval(timer));
  }

  const market = (symbol: string) => markets.value.find((m) => m.symbol === symbol) ?? null;
  const symbols = computed(() => markets.value.map((m) => m.symbol));

  return { markets, symbols, loaded, failure, refresh, market };
}

export type SpotMarketsState = ReturnType<typeof useSpotMarkets>;
