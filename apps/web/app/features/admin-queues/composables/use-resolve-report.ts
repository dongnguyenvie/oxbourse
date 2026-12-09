import { ReportDecision, type DismissReason } from '@repo/core';
import { adminResolveReport } from '~/core/api/__generated__/admin/admin-moderation/admin-moderation';
import type {
  ResolveReportInputBodyDecision,
  ResolveReportInputBodyDismissReason,
  SanctionInput,
} from '~/core/api/__generated__/admin/models';
import { adminCall } from '~/features/admin';
import type { ApiFailure } from '~/core/api/api-errors';

/** Closing a report (MOD-15, MOD-31, ADM-28): dismiss it, or sanction the member, which closes every open report on them. */
export function useResolveReport() {
  async function dismiss(
    reportId: string,
    dismissReason: DismissReason,
    note: string,
  ): Promise<ApiFailure | null> {
    const result = await adminCall(() =>
      adminResolveReport(reportId, {
        decision: ReportDecision.DISMISS as ResolveReportInputBodyDecision,
        dismissReason: dismissReason as ResolveReportInputBodyDismissReason,
        note,
      }),
    );
    return result.failure;
  }

  async function takeAction(
    reportId: string,
    action: SanctionInput,
    note: string,
  ): Promise<ApiFailure | null> {
    const result = await adminCall(() =>
      adminResolveReport(reportId, {
        decision: ReportDecision.ACTION as ResolveReportInputBodyDecision,
        action,
        note,
      }),
    );
    return result.failure;
  }

  return { dismiss, takeAction };
}
