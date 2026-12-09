import type { MemberStatus, SubscriptionTier } from '@repo/core';
import type { AdminUsersParams, UserListItem } from '~/core/api/__generated__/admin/models';
import { adminUsers } from '~/core/api/__generated__/admin/admin-users/admin-users';
import type { ApiFailure } from '~/core/api/api-errors';
import { adminCall, useCursorPages } from '~/features/admin';
import { reactive, ref } from 'vue';

export type AdminUserRow = UserListItem;

/** ADM-10: 25 per page, newest first. */
const PAGE_SIZE = 25;

export interface AdminUsersFilters {
  query: string;
  status: MemberStatus | null;
  tier: SubscriptionTier | null;
  flagged: boolean;
  hasOpenReport: boolean;
}

/**
 * Member search (ADM-8..10). Searching by email or Google/Apple subject
 * without `user:read_private` answers `FORBIDDEN`, shown as the error.
 */
export function useAdminUsers() {
  const filters = reactive<AdminUsersFilters>({
    query: '',
    status: null,
    tier: null,
    flagged: false,
    hasOpenReport: false,
  });
  const rows = ref<AdminUserRow[]>([]);
  const loading = ref(true);
  const busy = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const pages = useCursorPages();

  async function load() {
    busy.value = true;
    const params: AdminUsersParams = {
      first: PAGE_SIZE,
      after: pages.after.value ?? undefined,
      query: filters.query.trim() || undefined,
      status: filters.status ?? undefined,
      tier: filters.tier ?? undefined,
      flagged: filters.flagged ? 'true' : undefined,
      hasOpenReport: filters.hasOpenReport ? 'true' : undefined,
    };
    const result = await adminCall(() => adminUsers(params));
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

  /** New filters start again from page 1. */
  function search() {
    pages.reset();
    return load();
  }

  function goTo(page: number) {
    pages.page.value = page;
    return load();
  }

  return { filters, rows, loading, busy, failure, pages, search, goTo };
}
