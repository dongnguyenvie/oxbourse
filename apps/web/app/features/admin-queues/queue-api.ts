import type { ReportReason } from '@repo/core';
import {
  adminModerationQueueCounts,
  adminReportQueue,
} from '~/core/api/__generated__/admin/admin-moderation/admin-moderation';
import type {
  AdminReportQueueReason,
  QueueCounts as ApiQueueCounts,
} from '~/core/api/__generated__/admin/models';
import { adminCall } from '~/features/admin';

/** MOD-31: page size of the report queue. */
const PAGE_SIZE = 25;

export type QueueCounts = ApiQueueCounts;

/** The queue in the API's order (MOD-31), counts per status (MOD-92). */
export async function fetchQueueCounts(): Promise<QueueCounts | null> {
  const result = await adminCall(() => adminModerationQueueCounts());
  return result.failure ? null : result.data.counts;
}

/**
 * "Next" from a report (ADM-28): the first open report in queue order, other
 * than the one just handled and not held by another moderator.
 */
export async function nextOpenReportId(
  currentId: string,
  reason: ReportReason | null,
  myAdminId: string | null,
): Promise<string | null> {
  const result = await adminCall(() =>
    adminReportQueue({ ...(reason ? { reason: reason as AdminReportQueueReason } : {}), first: PAGE_SIZE }),
  );
  if (result.failure) return null;
  const next = (result.data.data ?? []).find(
    (row) => row.id !== currentId && (!row.claim || row.claim.moderatorId === myAdminId),
  );
  return next?.id ?? null;
}
