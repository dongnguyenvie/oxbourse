import { useCallback } from 'react';
import type { ReportReason } from '@repo/core';
import { attempt, ok, usePending, type Result } from '@/core/api';
import { reportUser } from '@/core/api/__generated__/safety/safety';
import type { SafetyTarget } from '../types';

/**
 * SAF-9..17: the report also blocks. The caller runs `memberBlocked` when the
 * confirmation closes, so the screen underneath does not leave while it shows.
 */
export function useReportUser() {
  const { pending, track } = usePending();
  const report = useCallback(
    (target: SafetyTarget, reason: ReportReason, details: string): Promise<Result> =>
      track(async () => {
        const note = details.trim();
        const result = await attempt(() =>
          reportUser({
            userId: target.userId,
            reason,
            details: note || undefined,
            context: target.context,
            conversationId: target.conversationId ?? undefined,
          }),
        );
        return result.ok ? ok() : result;
      }),
    [track],
  );
  return { report, pending };
}
