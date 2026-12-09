import { members } from '~/core/api/__generated__/member/users/users';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { MEMBERS_PAGE, type MemberItem } from '../members-types';
import { computed, onMounted, ref } from 'vue';

/** The member directory (`GET /v1/members`), paged on `first` / `after`. */
export function useMembers() {
  const items = ref<MemberItem[]>([]);
  const cursor = ref<string | null>(null);
  const status = ref<'loading' | 'ready' | 'error'>('loading');
  const loadingMore = ref(false);
  const loadError = ref<ApiFailure | null>(null);
  const loadMoreError = ref<ApiFailure | null>(null);

  async function refresh() {
    status.value = 'loading';
    loadError.value = null;
    try {
      const page = await members({ first: MEMBERS_PAGE });
      items.value = page.data ?? [];
      cursor.value = page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null;
      status.value = 'ready';
    } catch (error) {
      loadError.value = errorFailure(error);
      status.value = 'error';
    }
  }

  async function loadMore() {
    if (!cursor.value || loadingMore.value) return;
    loadingMore.value = true;
    loadMoreError.value = null;
    try {
      const page = await members({ first: MEMBERS_PAGE, after: cursor.value });
      const held = new Set(items.value.map((item) => item.id));
      items.value = [...items.value, ...(page.data ?? []).filter((item) => !held.has(item.id))];
      cursor.value = page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null;
    } catch (error) {
      loadMoreError.value = errorFailure(error);
    } finally {
      loadingMore.value = false;
    }
  }

  onMounted(() => void refresh());

  return {
    items,
    status,
    loadError,
    loadingMore,
    loadMoreError,
    hasMore: computed(() => !!cursor.value),
    refresh,
    loadMore,
  };
}
