import { members } from '~/core/api/__generated__/member/users/users';
import type { MemberCard } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import { ref } from 'vue';

const PAGE_SIZE = 20;

/** The members list: `members` pages on `first` / `after`, with a name search. */
export function useMemberDirectory() {
  const items = ref<MemberCard[]>([]);
  const query = ref('');
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const hasNextPage = ref(false);
  let cursor: string | null = null;

  async function load(reset: boolean) {
    if (loading.value) return;
    loading.value = true;
    failure.value = null;
    if (reset) cursor = null;
    try {
      const page = await members({
        first: PAGE_SIZE,
        after: cursor ?? undefined,
        query: query.value.trim() || undefined,
      });
      items.value = reset ? (page.data ?? []) : [...items.value, ...(page.data ?? [])];
      hasNextPage.value = page.pageInfo.hasNextPage;
      cursor = page.pageInfo.endCursor;
    } catch (error) {
      failure.value = errorFailure(error);
    } finally {
      loading.value = false;
    }
  }

  const refresh = () => load(true);
  const loadMore = () => load(false);

  return { items, query, loading, failure, hasNextPage, refresh, loadMore };
}
