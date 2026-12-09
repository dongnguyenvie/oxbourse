import {
  adminApproveLedgerAdjustment,
  adminLedgerAdjustments,
  adminRejectLedgerAdjustment,
  adminRequestLedgerAdjustment,
} from '~/core/api/__generated__/admin/admin-ledger/admin-ledger';
import type { ActionResult, ApiFailure } from '~/core/api/api-errors';
import { adminCall, useCursorPages } from '~/features/admin';
import { ref } from 'vue';
import type {
  AdjustmentRequestForm,
  AdminLedgerAdjustment,
  AdminLedgerAdjustmentStatus,
} from '../admin-ledger-types';

const PAGE_SIZE = 20;

/**
 * Four-eyes adjustments (XAD-31): the queue by status, a new request, and the approve / reject of
 * another staff member's request. The API refuses the requester's own decision
 * (`FOUR_EYES_REQUIRED`) and a decided request (`ADJUSTMENT_DECIDED`).
 */
export function useLedgerAdjustments() {
  const status = ref<AdminLedgerAdjustmentStatus | null>('pending');
  const rows = ref<AdminLedgerAdjustment[]>([]);
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const result = await adminCall(() =>
      adminLedgerAdjustments({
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

  async function request(form: AdjustmentRequestForm): Promise<ActionResult<AdminLedgerAdjustment>> {
    const result = await adminCall(() =>
      adminRequestLedgerAdjustment({
        memberId: form.memberId.trim(),
        assetId: form.assetId.trim(),
        book: form.book,
        walletType: form.walletType,
        side: form.side,
        amount: form.amount.trim(),
        reason: form.reason.trim(),
      }),
    );
    if (result.failure) return result;
    await refresh();
    return { data: result.data.adjustment, failure: null };
  }

  async function decide(id: string, approve: boolean, note: string): Promise<ApiFailure | null> {
    const body = { note: note.trim() || undefined };
    const result = await adminCall(() =>
      approve ? adminApproveLedgerAdjustment(id, body) : adminRejectLedgerAdjustment(id, body),
    );
    if (result.failure) return result.failure;
    await refresh();
    return null;
  }

  return { status, rows, loading, busy, failure, pages, refresh, goTo, request, decide };
}
