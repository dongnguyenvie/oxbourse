import { SupportRequestStatus, type SupportCategory } from '@repo/core';
import type { SupportRequest } from '~/core/api/__generated__/admin/models';
import {
  adminCloseSupportRequest,
  adminSupportRequests,
} from '~/core/api/__generated__/admin/admin-support/admin-support';
import { adminCall, useCursorPages } from '~/features/admin';
import type { ActionResult, ApiFailure } from '~/core/api/api-errors';
import { reactive, ref } from 'vue';

export type SupportRequestRow = SupportRequest;

const PAGE_SIZE = 25;

export interface SupportRequestsFilters {
  status: SupportRequestStatus | null;
  category: SupportCategory | null;
}

/** Support inbox (APP-19, APP-20): safety first, then oldest first; open tickets by default. */
export function useSupportRequests() {
  const filters = reactive<SupportRequestsFilters>({ status: SupportRequestStatus.OPEN, category: null });
  const rows = ref<SupportRequestRow[]>([]);
  const total = ref(0);
  const loading = ref(true);
  const busy = ref(false);
  const closing = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const result = await adminCall(() =>
      adminSupportRequests({
        first: PAGE_SIZE,
        after: pages.after.value ?? undefined,
        status: filters.status ?? undefined,
        category: filters.category ?? undefined,
      }),
    );
    busy.value = false;
    loading.value = false;
    failure.value = result.failure;
    if (result.failure) {
      rows.value = [];
      return;
    }
    const { data, totalCount, pageInfo } = result.data;
    rows.value = data ?? [];
    total.value = totalCount;
    pages.received(pageInfo);
  }

  function search() {
    pages.reset();
    return load();
  }

  function goTo(page: number) {
    pages.page.value = page;
    return load();
  }

  /** The closed ticket, or the failure (`NOTE_REQUIRED`, `NO_RECIPIENT`, …), also kept in `failure`. */
  async function close(
    id: string,
    note: string,
    replyToMember: boolean,
  ): Promise<ActionResult<SupportRequestRow>> {
    closing.value = true;
    const result = await adminCall(() =>
      adminCloseSupportRequest(id, { note: note.trim() || undefined, replyToMember }),
    );
    closing.value = false;
    failure.value = result.failure;
    if (result.failure) return result;
    const closed = result.data.request;
    rows.value = rows.value.map((row) => (row.id === closed.id ? closed : row));
    return { data: closed, failure: null };
  }

  return { filters, rows, total, loading, busy, closing, failure, pages, search, goTo, close };
}
