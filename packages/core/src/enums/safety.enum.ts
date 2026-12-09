/**
 * Report and flag vocabularies (safety.md, moderation.md Queues).
 * Stored as strings in the database and exposed as OpenAPI string enums by the API.
 */

/** safety.md "Reasons". Stored upper-case; the clients map them to the EN / VI labels. */
export enum ReportReason {
  FAKE_PROFILE = 'FAKE_PROFILE',
  INAPPROPRIATE_PHOTOS = 'INAPPROPRIATE_PHOTOS',
  INAPPROPRIATE_MESSAGES = 'INAPPROPRIATE_MESSAGES',
  HARASSMENT = 'HARASSMENT',
  SPAM_SCAM = 'SPAM_SCAM',
  UNDERAGE = 'UNDERAGE',
  OFFLINE_BEHAVIOR = 'OFFLINE_BEHAVIOR',
  OTHER = 'OTHER',
}

/** SAF-9: where the report was filed from. */
export enum ReportContext {
  PROFILE = 'PROFILE',
  CHAT = 'CHAT',
}

export enum ReportStatus {
  OPEN = 'OPEN',
  IN_REVIEW = 'IN_REVIEW',
  ACTIONED = 'ACTIONED',
  DISMISSED = 'DISMISSED',
}

/** MOD-15 / SAF-22: how moderation closed a report. */
export enum ReportResolution {
  NOT_A_VIOLATION = 'NOT_A_VIOLATION',
  NO_ACTION = 'NO_ACTION',
  WARN = 'WARN',
  SUSPEND = 'SUSPEND',
  BAN = 'BAN',
  RESTORE = 'RESTORE',
}

/** Moderation queue priority (MOD-13). */
export enum ModerationPriority {
  NORMAL = 'NORMAL',
  URGENT = 'URGENT',
}

/**
 * Automatic flags for moderators. `RATE_LIMITED` a member who hit a hard cap (the report limit),
 * `AUTO_HIDDEN` SAF-18 / SAF-16.
 */
export enum UserFlagType {
  RATE_LIMITED = 'RATE_LIMITED',
  AUTO_HIDDEN = 'AUTO_HIDDEN',
}
