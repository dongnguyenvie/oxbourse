import type { UserFlagType } from '@repo/core';
import {
  adminDismissFlag,
  adminFlagQueue,
} from '~/core/api/__generated__/admin/admin-moderation/admin-moderation';
import type { AdminFlagQueueType, FlagItem } from '~/core/api/__generated__/admin/models';
import { adminCall, useCursorPages } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

export type FlagQueueRow = FlagItem;

const PAGE_SIZE = 25;

/** Flags queue (MOD-39): unresolved automatic flags, urgent first; a dismissed flag leaves the list. */
export function useFlagQueue(initialType: UserFlagType | null) {
  const type = ref<UserFlagType | null>(initialType);
  const rows = ref<FlagQueueRow[]>([]);
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const result = await adminCall(() =>
      adminFlagQueue({
        ...(type.value ? { type: type.value as AdminFlagQueueType } : {}),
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

  async function dismiss(id: string): Promise<ApiFailure | null> {
    const result = await adminCall(() => adminDismissFlag(id));
    if (!result.failure) rows.value = rows.value.filter((row) => row.id !== id);
    return result.failure;
  }

  return { type, rows, loading, busy, failure, pages, refresh, goTo, dismiss };
}
