import { computed, ref } from 'vue';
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
      markets.value = (await listFuturesMarkets()).data ?? [];
      loaded.value = true;
      failure.value = null;
    } catch (e) {
      failure.value = errorFailure(e);
    }
  }

  const market = (symbol: string) => markets.value.find((m) => m.symbol === symbol) ?? null;
  const symbols = computed(() => markets.value.map((m) => m.symbol));

  return { markets, symbols, loaded, failure, refresh, market };
}
