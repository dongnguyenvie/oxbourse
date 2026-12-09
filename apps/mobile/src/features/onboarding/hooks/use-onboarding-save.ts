import { useQueryClient } from '@tanstack/react-query';
import { attempt, ok, usePending, type Result } from '@/core/api';
import { completeOnboarding, getMeQueryKey, updateOnboarding } from '@/core/api/__generated__/users/users';
import { syncMemberStatus } from '../member-status';

/** ACC-183: saves the name, then completes onboarding (status ACTIVE) so routing moves to the tabs. */
export function useOnboardingSave() {
  const queryClient = useQueryClient();
  const { pending, track } = usePending();

  return {
    saveName: (firstName: string) =>
      track(async (): Promise<Result> => {
        const saved = await attempt(() => updateOnboarding({ firstName }));
        if (!saved.ok) return saved;
        const completed = await attempt(() => completeOnboarding());
        if (!completed.ok) return completed;
        queryClient.setQueryData(getMeQueryKey(), completed.value);
        await syncMemberStatus(completed.value.me);
        return ok();
      }),
    pending,
  };
}
