import { adminFuturesFundingRates } from '~/core/api/__generated__/admin/admin-futures/admin-futures';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall } from '~/features/admin';
import { ref } from 'vue';
import type { RiskFundingRate } from '../admin-futures-risk-types';

const HISTORY = 50;

/** The funding history of one symbol, newest first, and the next funding time (XAD-32, RSK-30, RSK-32). */
export function useRiskFunding() {
  const symbol = ref('');
  const rows = ref<RiskFundingRate[]>([]);
  const nextFundingTime = ref<number | null>(null);
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function load() {
    if (!symbol.value) return;
    loading.value = true;
    const result = await adminCall(() => adminFuturesFundingRates({ symbol: symbol.value, first: HISTORY }));
    loading.value = false;
    failure.value = result.failure;
    if (result.failure) {
      rows.value = [];
      nextFundingTime.value = null;
      return;
    }
    rows.value = result.data.data ?? [];
    nextFundingTime.value = result.data.nextFundingTime;
  }

  return { symbol, rows, nextFundingTime, loading, failure, load };
}
