import { useCallback } from 'react';
import { attempt, fail, ok, usePending, type Result } from '@/core/api';
import { blockUser } from '@/core/api/__generated__/safety/safety';
import { memberBlocked } from '../blocked';
import type { SafetyTarget } from '../types';

/** SAF-1..7: block, then the member leaves every list. NOT_FOUND means they are gone anyway. */
export function useBlockUser() {
  const { pending, track } = usePending();
  const block = useCallback(
    (target: SafetyTarget): Promise<Result> =>
      track(async () => {
        const result = await attempt(() => blockUser({ userId: target.userId }));
        if (!result.ok && result.error.code !== 'NOT_FOUND') return fail(result.error);
        memberBlocked(target);
        return ok();
      }),
    [track],
  );
  return { block, pending };
}
