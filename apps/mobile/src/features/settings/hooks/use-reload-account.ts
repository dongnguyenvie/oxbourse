import { useQueryClient } from '@tanstack/react-query';
import { getMeQueryKey, getMyIdentitiesQueryKey } from '@/core/api/__generated__/users/users';

/** After a change to a sign-in method: refetches the email on `me` and the identity list. */
export function useReloadAccount() {
  const queryClient = useQueryClient();
  return () =>
    Promise.all([
      queryClient.invalidateQueries({ queryKey: getMeQueryKey() }),
      queryClient.invalidateQueries({ queryKey: getMyIdentitiesQueryKey() }),
    ]);
}
