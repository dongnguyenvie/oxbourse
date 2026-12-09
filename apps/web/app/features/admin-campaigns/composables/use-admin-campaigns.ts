import { adminCampaigns } from '~/core/api/__generated__/admin/admin-notifications/admin-notifications';
import type { Campaign, PageInfo } from '~/core/api/__generated__/admin/models';
import { adminCall } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

export type AdminCampaignRow = Campaign;

const endCursorOf = (pageInfo?: PageInfo) => (pageInfo?.hasNextPage ? (pageInfo.endCursor ?? null) : null);

/** ADM-34: campaigns newest first, 25 at a time with "Load more". */
export function useAdminCampaigns() {
  const rows = ref<AdminCampaignRow[]>([]);
  const nextCursor = ref<string | null>(null);
  const loading = ref(false);
  const loadingMore = ref(false);
  const failure = ref<ApiFailure | null>(null);

  async function refresh() {
    loading.value = true;
    const result = await adminCall(() => adminCampaigns({ first: 25 }));
    loading.value = false;
    failure.value = result.failure;
    rows.value = result.data?.data ?? [];
    nextCursor.value = endCursorOf(result.data?.pageInfo);
  }

  async function loadMore() {
    if (!nextCursor.value) return;
    loadingMore.value = true;
    const result = await adminCall(() => adminCampaigns({ first: 25, after: nextCursor.value! }));
    loadingMore.value = false;
    if (result.failure) {
      failure.value = result.failure;
      return;
    }
    rows.value = [...rows.value, ...(result.data.data ?? [])];
    nextCursor.value = endCursorOf(result.data.pageInfo);
  }

  return { rows, nextCursor, loading, loadingMore, failure, refresh, loadMore };
}
