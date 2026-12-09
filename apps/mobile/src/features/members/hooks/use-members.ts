import { useCallback, useEffect, useRef, useState } from 'react';
import { attempt, type ApiError } from '@/core/api';
import { members } from '@/core/api/__generated__/users/users';
import type { MemberCard } from '@/core/api';

/** One page of the directory. */
const PAGE_SIZE = 30;

type Status = 'loading' | 'ready' | 'error';

/**
 * The member directory (`GET /v1/members`): active members except me and the ones I blocked,
 * paged on `first` / `after`, optionally narrowed by a first-name `query`. A new query starts over;
 * a stale response is dropped.
 */
export function useMembers(query: string) {
  const [items, setItems] = useState<MemberCard[]>([]);
  const [status, setStatus] = useState<Status>('loading');
  const [error, setError] = useState<ApiError | null>(null);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [loadingMore, setLoadingMore] = useState(false);
  const [refreshing, setRefreshing] = useState(false);
  const generation = useRef(0);

  const load = useCallback(
    async (reset: boolean, after?: string) => {
      const gen = reset ? ++generation.current : generation.current;
      if (!reset) setLoadingMore(true);
      const result = await attempt(() =>
        members({ first: PAGE_SIZE, after, query: query.trim() || undefined }),
      );
      if (gen !== generation.current) return;
      setLoadingMore(false);
      setRefreshing(false);
      if (!result.ok) {
        if (reset) {
          setError(result.error);
          setStatus('error');
        }
        return;
      }
      const page = result.value;
      setItems((current) => {
        const base = reset ? [] : current;
        const seen = new Set(base.map((m) => m.id));
        return [...base, ...(page.data ?? []).filter((m) => !seen.has(m.id))];
      });
      setNextCursor(page.pageInfo.hasNextPage ? (page.pageInfo.endCursor ?? null) : null);
      setError(null);
      setStatus('ready');
    },
    [query],
  );

  useEffect(() => {
    setStatus('loading');
    const timer = setTimeout(() => void load(true), 250);
    return () => clearTimeout(timer);
  }, [load]);

  const loadMore = useCallback(() => {
    if (!nextCursor || loadingMore) return;
    void load(false, nextCursor);
  }, [load, nextCursor, loadingMore]);

  const refresh = useCallback(() => {
    setRefreshing(true);
    void load(true);
  }, [load]);

  return { items, status, error, loadingMore, refreshing, loadMore, refresh };
}
