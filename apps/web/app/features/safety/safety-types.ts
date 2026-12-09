import { ReportContext, ReportReason } from '@repo/core';

/** The reasons in the order of the spec's table (safety.md Reasons). */
export const REPORT_REASONS = [
  ReportReason.FAKE_PROFILE,
  ReportReason.INAPPROPRIATE_PHOTOS,
  ReportReason.INAPPROPRIATE_MESSAGES,
  ReportReason.HARASSMENT,
  ReportReason.SPAM_SCAM,
  ReportReason.UNDERAGE,
  ReportReason.OFFLINE_BEHAVIOR,
  ReportReason.OTHER,
] as const;

/** Who the block or report is about, and where it was started (SAF-9). */
export interface SafetyTarget {
  userId: string;
  name: string | null;
  context: ReportContext;
  /** From a chat: the conversation whose last messages become evidence (SAF-12). */
  conversationId?: string | null;
  /** Where to go once the person is gone (WEB-67); stays put when omitted. */
  leaveTo?: string;
}

export type SafetyDialog = { kind: 'block' | 'report'; target: SafetyTarget };

declare module '~/core/events/app-events' {
  interface AppEvents {
    /** The API blocked this person (SAF-3): every feature drops them from its lists. */
    'user.blocked': { userId: string };
  }
}
