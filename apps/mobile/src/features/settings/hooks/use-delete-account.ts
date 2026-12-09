import { attempt, ok, usePending, type Result } from '@/core/api';
import { deleteAccount as deleteAccountRequest } from '@/core/api/__generated__/users/users';
import { sessionStore } from '@/core/session';
import { resetAnalytics } from '@/core/observability';

/** ACC-60, ACC-104: optional reason, then the session is cleared and the root layout opens Welcome. */
export function useDeleteAccount() {
  const { pending, track } = usePending();
  const deleteAccount = (reason: string): Promise<Result> =>
    track(async () => {
      const trimmed = reason.trim();
      const result = await attempt(() => deleteAccountRequest(trimmed ? { reason: trimmed } : {}));
      if (!result.ok) return result;
      resetAnalytics();
      await sessionStore.clear();
      return ok();
    });
  return { deleteAccount, pending };
}
