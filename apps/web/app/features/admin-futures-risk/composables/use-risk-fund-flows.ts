import {
  adminFuturesInsuranceFlows,
  adminFuturesInsuranceFund,
  adminFuturesLiquidations,
} from '~/core/api/__generated__/admin/admin-futures/admin-futures';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall, useCursorPages } from '~/features/admin';
import { ref } from 'vue';
import type { RiskFundFlow, RiskInsuranceFund } from '../admin-futures-risk-types';

const PAGE_SIZE = 20;

/** Pages of ledger entries newest first: the insurance fund's flows, or the liquidation entries (XAD-32, RSK-25). */
function useFlowPages(kind: 'insurance' | 'liquidations') {
  const rows = ref<RiskFundFlow[]>([]);
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const params = { first: PAGE_SIZE, after: pages.after.value ?? undefined };
    const result = await adminCall(() =>
      kind === 'insurance' ? adminFuturesInsuranceFlows(params) : adminFuturesLiquidations(params),
    );
    busy.value = false;
    loading.value = false;
    failure.value = result.failure;
    if (result.failure) {
      rows.value = [];
      return;
    }
    rows.value = result.data.data ?? [];
    pages.received(result.data.pageInfo);
  }

  function refresh() {
    pages.reset();
    return load();
  }

  function goTo(page: number) {
    pages.page.value = page;
    return load();
  }

  return { rows, loading, busy, failure, pages, refresh, goTo };
}

/** The insurance fund (XAD-32, RSK-21, RSK-22): its balance, the symbols paused to reduce-only and its flows. */
export function useRiskInsuranceFund() {
  const fund = ref<RiskInsuranceFund | null>(null);
  const fundFailure = ref<ApiFailure | null>(null);
  const flows = useFlowPages('insurance');

  async function refresh() {
    const [result] = await Promise.all([adminCall(() => adminFuturesInsuranceFund()), flows.refresh()]);
    fundFailure.value = result.failure;
    if (!result.failure) fund.value = result.data;
  }

  return { fund, fundFailure, flows, refresh };
}

/** The liquidation entries of the ledger, newest first (XAD-32, RSK-25). */
export function useRiskLiquidations() {
  return useFlowPages('liquidations');
}
