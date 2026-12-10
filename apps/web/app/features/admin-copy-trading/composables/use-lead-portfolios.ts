import {
  adminLeadPortfolios,
  adminRestoreLeadPortfolio,
  adminSetLeadPortfolioCaps,
  adminSetLeadPortfolioHidden,
  adminSuspendLeadPortfolio,
} from '~/core/api/__generated__/admin/admin-copytrading/admin-copytrading';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall, useCursorPages } from '~/features/admin';
import { ref } from 'vue';
import type { CopyLeadPortfolio, PortfolioFilter } from '../admin-copy-trading-types';

const PAGE_SIZE = 20;

/** The lead portfolios for staff (CPY-50, `exchange:copy_write`): the list and suspend, restore, hide, show and caps. */
export function useLeadPortfolios() {
  const rows = ref<CopyLeadPortfolio[]>([]);
  const status = ref<PortfolioFilter>('');
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const result = await adminCall(() =>
      adminLeadPortfolios({
        first: PAGE_SIZE,
        ...(status.value ? { status: status.value } : {}),
        ...(pages.after.value ? { after: pages.after.value } : {}),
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

  /** Runs a write and merges the portfolio it answers into the page; the failure, if any. */
  async function write(run: () => Promise<{ portfolio: CopyLeadPortfolio }>): Promise<ApiFailure | null> {
    const result = await adminCall(run);
    if (result.failure) return result.failure;
    const next = result.data.portfolio;
    const at = rows.value.findIndex((p) => p.id === next.id);
    if (at >= 0) rows.value.splice(at, 1, next);
    return null;
  }

  const clean = (reason: string) => reason.trim();

  return {
    rows,
    status,
    loading,
    busy,
    failure,
    pages,
    refresh,
    goTo,
    suspend: (id: string, reason: string) =>
      write(() => adminSuspendLeadPortfolio(id, { reason: clean(reason) })),
    restore: (id: string, reason: string) =>
      write(() => adminRestoreLeadPortfolio(id, { reason: clean(reason) })),
    setHidden: (id: string, hidden: boolean, reason: string) =>
      write(() => adminSetLeadPortfolioHidden(id, { hidden, reason: clean(reason) })),
    setCap: (id: string, staffMaxCopiers: number, reason: string) =>
      write(() => adminSetLeadPortfolioCaps(id, { staffMaxCopiers, reason: clean(reason) })),
  };
}
