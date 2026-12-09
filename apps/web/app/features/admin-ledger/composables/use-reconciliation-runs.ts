import {
  adminReconciliationRun,
  adminReconciliationRuns,
  adminRunReconciliation,
} from '~/core/api/__generated__/admin/admin-ledger/admin-ledger';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall, useCursorPages } from '~/features/admin';
import { ref } from 'vue';
import type { AdminReconciliationDrift, AdminReconciliationRun } from '../admin-ledger-types';

const PAGE_SIZE = 20;

/** Reconciliation runs (LED-50, XAD-31): newest first, the drift of one run, and a staff run now. */
export function useReconciliationRuns() {
  const rows = ref<AdminReconciliationRun[]>([]);
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  const selected = ref<AdminReconciliationRun | null>(null);
  const drifts = ref<AdminReconciliationDrift[]>([]);
  const driftsLoading = ref(false);
  const driftsFailure = ref<ApiFailure | null>(null);

  async function load() {
    busy.value = true;
    const result = await adminCall(() =>
      adminReconciliationRuns({ first: PAGE_SIZE, after: pages.after.value ?? undefined }),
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

  /** Queues a run now; the list shows it as queued, then `refresh()` shows its outcome. */
  async function runNow(): Promise<ApiFailure | null> {
    const result = await adminCall(() => adminRunReconciliation());
    if (result.failure) return result.failure;
    await refresh();
    return null;
  }

  async function open(run: AdminReconciliationRun) {
    selected.value = run;
    drifts.value = [];
    driftsFailure.value = null;
    if (run.driftCount === 0) return;
    driftsLoading.value = true;
    const result = await adminCall(() => adminReconciliationRun(run.id));
    driftsLoading.value = false;
    driftsFailure.value = result.failure;
    if (result.failure) return;
    selected.value = result.data.run;
    drifts.value = result.data.drifts ?? [];
  }

  function close() {
    selected.value = null;
  }

  return {
    rows,
    loading,
    busy,
    failure,
    pages,
    refresh,
    goTo,
    runNow,
    selected,
    drifts,
    driftsLoading,
    driftsFailure,
    open,
    close,
  };
}
