import { readApiError } from '@/core/api';
import { useMe as useMeQuery } from '@/core/api/__generated__/users/users';

/** The one `me` query (ENG-230): onboarding, home and settings all read the member through it. */
export function useMe() {
  const query = useMeQuery({ query: { staleTime: 0 } });
  const me = query.data?.me ?? null;
  return {
    me,
    loading: query.isPending,
    error: me ? null : query.error ? readApiError(query.error) : null,
    reload: () => query.refetch(),
  };
}
