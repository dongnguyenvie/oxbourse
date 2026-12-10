import { ref } from 'vue';
import { getLeadTrader } from '~/core/api/__generated__/member/copytrading/copytrading';
import type { LeadTrader } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';

/** XUI-18: one lead trader (CPY-43); a 404 is a failure the page shows as not found. */
export function useLeadTrader(portfolioId: () => string) {
  const trader = ref<LeadTrader | null>(null);
  const loaded = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    try {
      trader.value = (await getLeadTrader(portfolioId())).leadTrader;
      loaded.value = true;
      failure.value = null;
    } catch (e) {
      failure.value = errorFailure(e);
    }
  }

  return { trader, loaded, failure, refresh };
}
