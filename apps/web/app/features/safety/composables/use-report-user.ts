import { reportUser } from '~/core/api/__generated__/member/safety/safety';
import type { ReportUserInputContext, ReportUserInputReason } from '~/core/api/__generated__/member/models';
import { errorFailure, type ApiFailure } from '~/core/api/api-errors';
import type { ReportReason } from '@repo/core';
import type { SafetyTarget } from '../safety-types';
import { ref } from 'vue';

/** SAF-9..17: files a report with its context and, from a chat, the conversation id; it also blocks (SAF-10). */
export function useReportUser() {
  const pending = ref(false);

  async function report(
    target: SafetyTarget,
    reason: ReportReason,
    details: string | null,
  ): Promise<ApiFailure | null> {
    pending.value = true;
    try {
      await reportUser({
        userId: target.userId,
        reason: reason as ReportUserInputReason,
        details: details ?? undefined,
        context: target.context as ReportUserInputContext,
        conversationId: target.conversationId ?? undefined,
      });
      return null;
    } catch (e) {
      return errorFailure(e);
    } finally {
      pending.value = false;
    }
  }

  return { pending, report };
}
