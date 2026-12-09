import { ref, watch } from 'vue';
import { listLeaderboard } from '~/core/api/__generated__/member/copytrading/copytrading';
import type { LeaderboardEntry } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import type { LeaderboardPeriod, LeaderboardSort } from '../copy-format';

const PAGE_SIZE = 12;

/** XUI-18: the leaderboard of CPY-42 for one period and sort, a page at a time on `after`. */
export function useLeaderboard() {
  const period = ref<LeaderboardPeriod>('30d');
  const sort = ref<LeaderboardSort>('roi');
  const entries = ref<LeaderboardEntry[]>([]);
  const loaded = ref(false);
  const loading = ref(false);
  const failure = ref<ApiFailure | null>(null);
  const cursor = ref<string | null>(null);
  const hasMore = ref(false);
  let run = 0;

  async function fetchPage(after: string | null) {
    const mine = ++run;
    loading.value = true;
    try {
      const page = await listLeaderboard({
        first: PAGE_SIZE,
        period: period.value,
        sort: sort.value,
        ...(after ? { after } : {}),
      });
      if (mine !== run) return;
      entries.value = [...(after ? entries.value : []), ...(page.data ?? [])];
      cursor.value = page.pageInfo.endCursor ?? null;
      hasMore.value = page.pageInfo.hasNextPage;
      loaded.value = true;
      failure.value = null;
    } catch (e) {
      if (mine !== run) return;
      failure.value = errorFailure(e);
    } finally {
      if (mine === run) loading.value = false;
    }
  }

  const refresh = () => fetchPage(null);
  const loadMore = () => (cursor.value ? fetchPage(cursor.value) : Promise.resolve());

  watch([period, sort], () => {
    loaded.value = false;
    void refresh();
  });

  return { period, sort, entries, loaded, loading, failure, hasMore, refresh, loadMore };
}

export type LeaderboardState = ReturnType<typeof useLeaderboard>;
