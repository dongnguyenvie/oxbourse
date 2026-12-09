import { PermissionKey } from '@repo/core';
import { MemberStatus, ModerationActionType, ReportReason } from '@repo/core';

/**
 * Reason keys offered by the action form (MOD-16). They mirror the report
 * reasons, lower-cased, so a sanction reads the same as the report behind it;
 * `underage` is the key MOD-18 names.
 */
export const SANCTION_REASONS = [
  'fake_profile',
  'harassment',
  'inappropriate_messages',
  'inappropriate_photos',
  'offline_behavior',
  'spam_scam',
  'underage',
  'other',
] as const;

export type SanctionReason = (typeof SANCTION_REASONS)[number];

/** The sanction reason a report reason reads as, to prefill Take action from a report (ADM-28). */
export const REPORT_REASON_SANCTION: Record<ReportReason, SanctionReason> = {
  [ReportReason.FAKE_PROFILE]: 'fake_profile',
  [ReportReason.HARASSMENT]: 'harassment',
  [ReportReason.INAPPROPRIATE_MESSAGES]: 'inappropriate_messages',
  [ReportReason.INAPPROPRIATE_PHOTOS]: 'inappropriate_photos',
  [ReportReason.OFFLINE_BEHAVIOR]: 'offline_behavior',
  [ReportReason.SPAM_SCAM]: 'spam_scam',
  [ReportReason.UNDERAGE]: 'underage',
  [ReportReason.OTHER]: 'other',
};

/** MOD-16 and moderation.md Actions; the API (`MODERATION_RULES`) enforces the same. */
export const SANCTION_RULES = { noteMin: 10, noteMax: 2000, suspendDaysMin: 1, suspendDaysMax: 90 } as const;

export const ACTION_PERMISSION: Record<ModerationActionType, PermissionKey> = {
  [ModerationActionType.WARN]: PermissionKey.USER_WARN,
  [ModerationActionType.SUSPEND]: PermissionKey.USER_SUSPEND,
  [ModerationActionType.BAN]: PermissionKey.USER_BAN,
  [ModerationActionType.RESTORE]: PermissionKey.USER_RESTORE,
};

/** Which actions make sense for a status: restore only lifts something, a ban only lands on a live account. */
export function availableActions(status: MemberStatus): ModerationActionType[] {
  if (status === MemberStatus.DELETED) return [];
  if (status === MemberStatus.BANNED) return [ModerationActionType.RESTORE];
  const sanctions = [ModerationActionType.WARN, ModerationActionType.SUSPEND, ModerationActionType.BAN];
  return status === MemberStatus.SUSPENDED || status === MemberStatus.HIDDEN
    ? [...sanctions, ModerationActionType.RESTORE]
    : sanctions;
}
