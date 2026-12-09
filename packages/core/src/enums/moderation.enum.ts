/**
 * Moderation queue, sanction and appeal vocabularies (moderation.md).
 * Stored as strings in the database and exposed as OpenAPI string enums by the API.
 */

/** moderation.md Actions: the sanctions a moderator takes on a member. */
export enum ModerationActionType {
  WARN = 'WARN',
  SUSPEND = 'SUSPEND',
  BAN = 'BAN',
  RESTORE = 'RESTORE',
}

/** MOD-12: what a claim holds. */
export enum QueueItemType {
  REPORT = 'REPORT',
}

export enum ReportDecision {
  DISMISS = 'DISMISS',
  ACTION = 'ACTION',
}

/** MOD-15: how a dismissed report is stored. */
export enum DismissReason {
  NOT_A_VIOLATION = 'NOT_A_VIOLATION',
  NO_ACTION = 'NO_ACTION',
}

/** MOD-81: what the sign-in refusal says about appealing the sanction. */
export enum AppealStatus {
  NONE = 'NONE',
  PENDING = 'PENDING',
  UPHELD = 'UPHELD',
  OVERTURNED = 'OVERTURNED',
  UNAVAILABLE = 'UNAVAILABLE',
}

/** MOD-85. */
export enum AppealDecision {
  UPHOLD = 'UPHOLD',
  OVERTURN = 'OVERTURN',
}
