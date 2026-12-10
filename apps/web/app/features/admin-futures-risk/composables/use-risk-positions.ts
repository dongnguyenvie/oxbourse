import { adminListFuturesPositions } from '~/core/api/__generated__/admin/admin-futures/admin-futures';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall, useCursorPages } from '~/features/admin';
import { ref } from 'vue';
import type { RiskPosition } from '../admin-futures-risk-types';

const PAGE_SIZE = 20;

/** Open positions, the highest margin ratio first (XAD-32, RSK-3), optionally of one symbol. */
export function useRiskPositions() {
  const symbol = ref('');
  const rows = ref<RiskPosition[]>([]);
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const result = await adminCall(() =>
      adminListFuturesPositions({
        first: PAGE_SIZE,
        after: pages.after.value ?? undefined,
        symbol: symbol.value || undefined,
      }),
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

  return { symbol, rows, loading, busy, failure, pages, refresh, goTo };
}
