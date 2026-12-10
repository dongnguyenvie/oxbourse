import { adminFuturesMarkets } from '~/core/api/__generated__/admin/admin-futures/admin-futures';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall } from '~/features/admin';
import { ref } from 'vue';
import type { RiskMarket } from '../admin-futures-risk-types';

/** The perp markets with their per-symbol risk parameters (XAD-32): max leverage, maintenance margin, fees, status. */
export function useRiskMarkets() {
  const markets = ref<RiskMarket[]>([]);
  const loading = ref(true);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    const result = await adminCall(() => adminFuturesMarkets());
    loading.value = false;
    failure.value = result.failure;
    if (!result.failure) markets.value = result.data.markets;
  }

  return { markets, loading, failure, refresh };
}
