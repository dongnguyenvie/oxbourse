import {
  adminApproveLeadApplication,
  adminListLeadApplications,
  adminRejectLeadApplication,
} from '~/core/api/__generated__/admin/admin-copytrading/admin-copytrading';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall, useCursorPages } from '~/features/admin';
import { ref } from 'vue';
import type { ApplicationFilter, CopyLeadApplication } from '../admin-copy-trading-types';

const PAGE_SIZE = 20;

/** The lead trader applications for staff (CPY-50, `exchange:copy_write`): the queue by status, approve and reject. */
export function useLeadApplications() {
  const rows = ref<CopyLeadApplication[]>([]);
  const status = ref<ApplicationFilter>('pending');
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const result = await adminCall(() =>
      adminListLeadApplications({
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

  /** Approves an application (the portfolio is created with the CPY-3 defaults); the failure, if any. */
  async function approve(id: string, reason: string): Promise<ApiFailure | null> {
    const note = reason.trim();
    const result = await adminCall(() => adminApproveLeadApplication(id, note ? { reason: note } : {}));
    if (!result.failure) await load();
    return result.failure;
  }

  /** Rejects an application with the reason the applicant sees; the failure, if any. */
  async function reject(id: string, reason: string): Promise<ApiFailure | null> {
    const result = await adminCall(() => adminRejectLeadApplication(id, { reason: reason.trim() }));
    if (!result.failure) await load();
    return result.failure;
  }

  return { rows, status, loading, busy, failure, pages, refresh, goTo, approve, reject };
}
