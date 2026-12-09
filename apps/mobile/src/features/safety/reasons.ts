import { ReportReason } from '@repo/core';

/** The report reasons in the spec's order (safety.md Reasons); labels are `safety.reasons.<key>`. */
export const REPORT_REASONS: ReportReason[] = [
  ReportReason.FAKE_PROFILE,
  ReportReason.INAPPROPRIATE_PHOTOS,
  ReportReason.INAPPROPRIATE_MESSAGES,
  ReportReason.HARASSMENT,
  ReportReason.SPAM_SCAM,
  ReportReason.UNDERAGE,
  ReportReason.OFFLINE_BEHAVIOR,
  ReportReason.OTHER,
];
