import {
  adminApproveWithdrawal,
  adminFailWithdrawal,
  adminRejectWithdrawal,
  adminListWithdrawals,
  adminReplaceWithdrawal,
} from '~/core/api/__generated__/admin/admin-wallet/admin-wallet';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall, useCursorPages } from '~/features/admin';
import { ref } from 'vue';
import type { AdminWithdrawalRow, AdminWithdrawalStatus } from '../admin-wallet-types';

const PAGE_SIZE = 20;

/**
 * The withdrawals queue (XAD-30, WAL-21): rows by state, oldest first, the approve / reject of
 * a request waiting for review, and the replace / fail of a stuck one (WAL-25). Above the dual threshold the first approval only records the
 * approver; the API refuses the same approver again (`SECOND_APPROVER_REQUIRED`) and a request
 * that left `REQUESTED` (`WITHDRAWAL_NOT_PENDING`).
 */
export function useWithdrawalsQueue() {
  const status = ref<AdminWithdrawalStatus | null>('REQUESTED');
  const rows = ref<AdminWithdrawalRow[]>([]);
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const result = await adminCall(() =>
      adminListWithdrawals({
        first: PAGE_SIZE,
        after: pages.after.value ?? undefined,
        status: status.value ?? undefined,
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

  async function approve(id: string): Promise<ApiFailure | null> {
    const result = await adminCall(() => adminApproveWithdrawal(id));
    if (result.failure) return result.failure;
    await load();
    return null;
  }

  async function reject(id: string, reason: string): Promise<ApiFailure | null> {
    const result = await adminCall(() => adminRejectWithdrawal(id, { reason: reason.trim() }));
    if (result.failure) return result.failure;
    await load();
    return null;
  }

  async function replace(id: string): Promise<ApiFailure | null> {
    const result = await adminCall(() => adminReplaceWithdrawal(id));
    if (result.failure) return result.failure;
    await load();
    return null;
  }

  async function fail(id: string, reason: string): Promise<ApiFailure | null> {
    const result = await adminCall(() => adminFailWithdrawal(id, { reason: reason.trim() }));
    if (result.failure) return result.failure;
    await load();
    return null;
  }

  return { status, rows, loading, busy, failure, pages, refresh, goTo, approve, reject, replace, fail };
}
