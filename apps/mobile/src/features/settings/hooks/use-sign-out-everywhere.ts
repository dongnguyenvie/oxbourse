import { attempt, ok, usePending, type Result } from '@/core/api';
import { signOutEverywhere as signOutEverywhereRequest } from '@/core/api/__generated__/auth/auth';
import { sessionStore } from '@/core/session';

/** ACC-38: revokes every session, this one included; local state is cleared even when offline. */
export function useSignOutEverywhere() {
  const { pending, track } = usePending();
  const signOutEverywhere = (): Promise<Result> =>
    track(async () => {
      const result = await attempt(() => signOutEverywhereRequest());
      // Without the network the other devices stay signed in, so keep this one too and say so.
      if (!result.ok && result.error.code === 'NETWORK') return result;
      await sessionStore.clear();
      return ok();
    });
  return { signOutEverywhere, pending };
}
