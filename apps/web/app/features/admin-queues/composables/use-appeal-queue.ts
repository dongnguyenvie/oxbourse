import { AppealStatus, type AppealDecision } from '@repo/core';
import {
  adminAppealQueue,
  adminDecideBanAppeal,
} from '~/core/api/__generated__/admin/admin-moderation/admin-moderation';
import type {
  AdminAppealQueueStatus,
  AppealItem,
  DecideBanAppealInputBodyDecision,
} from '~/core/api/__generated__/admin/models';
import { adminCall, useCursorPages } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { ref, watch } from 'vue';

export type AppealQueueRow = AppealItem;

const PAGE_SIZE = 20;

/** Appeal queue (MOD-84): pending oldest first; decided ones newest first. A decided appeal leaves the pending list. */
export function useAppealQueue() {
  const status = ref<AppealStatus>(AppealStatus.PENDING);
  const rows = ref<AppealQueueRow[]>([]);
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const result = await adminCall(() =>
      adminAppealQueue({
        status: status.value as AdminAppealQueueStatus,
        first: PAGE_SIZE,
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

  async function decide(id: string, decision: AppealDecision, note: string): Promise<ApiFailure | null> {
    const result = await adminCall(() =>
      adminDecideBanAppeal(id, { decision: decision as DecideBanAppealInputBodyDecision, note }),
    );
    if (!result.failure) rows.value = rows.value.filter((row) => row.id !== id);
    return result.failure;
  }

  watch(status, () => void refresh());

  return { status, rows, loading, busy, failure, pages, refresh, goTo, decide };
}
