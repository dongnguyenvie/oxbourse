import type { ReportReason, ReportStatus } from '@repo/core';
import { adminReportQueue } from '~/core/api/__generated__/admin/admin-moderation/admin-moderation';
import type {
  AdminReportQueueReason,
  AdminReportQueueStatus,
  ReportItem,
} from '~/core/api/__generated__/admin/models';
import { adminCall, useCursorPages } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { fetchQueueCounts, type QueueCounts } from '../queue-api';
import { reactive, ref } from 'vue';

export type ReportQueueRow = ReportItem;

const PAGE_SIZE = 25;

export interface ReportQueueFilters {
  /** null: open (`OPEN` and `IN_REVIEW`), the API's default. */
  status: ReportStatus | null;
  reason: ReportReason | null;
}

/** Report queue (admin.md Screens, MOD-31): status and reason filters, cursor pages. */
export function useReportQueue(initial: Partial<ReportQueueFilters> = {}) {
  const filters = reactive<ReportQueueFilters>({ status: null, reason: null, ...initial });
  const rows = ref<ReportQueueRow[]>([]);
  const counts = ref<QueueCounts | null>(null);
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const [result, nextCounts] = await Promise.all([
      adminCall(() =>
        adminReportQueue({
          ...(filters.status ? { status: filters.status as AdminReportQueueStatus } : {}),
          ...(filters.reason ? { reason: filters.reason as AdminReportQueueReason } : {}),
          first: PAGE_SIZE,
          ...(pages.after.value ? { after: pages.after.value } : {}),
        }),
      ),
      fetchQueueCounts(),
    ]);
    busy.value = false;
    loading.value = false;
    counts.value = nextCounts;
    failure.value = result.failure;
    if (result.failure) {
      rows.value = [];
      return;
    }
    rows.value = result.data.data ?? [];
    pages.received(result.data.pageInfo);
  }

  function search() {
    pages.reset();
    return load();
  }

  function goTo(page: number) {
    pages.page.value = page;
    return load();
  }

  return { filters, rows, counts, loading, busy, failure, pages, search, goTo };
}
