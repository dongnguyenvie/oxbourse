import { AuthProvider } from '@repo/core';
import { useMemo } from 'react';
import { readApiError } from '@/core/api';
import { useMyIdentities } from '@/core/api/__generated__/users/users';
import { useMe } from '@/features/onboarding';

/** Account email and linked sign-in methods (ACC-20..23). */
export function useSettingsMe() {
  const { me, loading: meLoading, error: meError, reload: reloadMe } = useMe();
  const query = useMyIdentities({ query: { staleTime: 0 } });
  const identities = useMemo(
    () => (query.data?.identities ?? []).map((i) => ({ ...i, provider: i.provider as AuthProvider })),
    [query.data],
  );
  return {
    email: me?.email ?? null,
    identities,
    phone: identities.find((i) => i.provider === AuthProvider.PHONE)?.phone ?? null,
    loading: query.isPending || meLoading,
    error: query.data && me ? null : query.error ? readApiError(query.error) : meError,
    reload: () => {
      reloadMe();
      void query.refetch();
    },
  };
}
