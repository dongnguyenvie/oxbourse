import { computed, onScopeDispose, ref } from 'vue';
import { MARKETS_POLL_MS } from '~/shared/utils/constants';
import { listFuturesMarkets } from '~/core/api/__generated__/member/futures/futures';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import type { PerpMarket } from '../futures-trade-types';

/** FUT-2: the perp markets with their filters and leverage cap; `market(symbol)` is `null` until loaded or when unknown. */
export function usePerpMarkets() {
  const markets = ref<PerpMarket[]>([]);
  const loaded = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    try {
      markets.value = (await listFuturesMarkets()).markets;
      loaded.value = true;
      failure.value = null;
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
