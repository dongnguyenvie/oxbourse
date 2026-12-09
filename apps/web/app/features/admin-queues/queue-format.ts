import { ReportStatus } from '@repo/core';
import type { QueueCounts } from './queue-api';

/** Open reports are `OPEN` plus `IN_REVIEW`, the queue's default view. */
export function openReportCount(counts: QueueCounts | null): number {
  return (counts?.reportsByStatus ?? [])
    .filter((row) => row.status === ReportStatus.OPEN || row.status === ReportStatus.IN_REVIEW)
    .reduce((sum, row) => sum + row.count, 0);
}

export function statusCount(counts: QueueCounts | null, status: ReportStatus): number {
  return (counts?.reportsByStatus ?? []).find((row) => row.status === status)?.count ?? 0;
}

/** A screening confidence (0–100) as a whole percent. */
export const percent = (confidence: number | null | undefined) =>
  confidence === null || confidence === undefined ? '—' : `${Math.round(confidence)}%`;
