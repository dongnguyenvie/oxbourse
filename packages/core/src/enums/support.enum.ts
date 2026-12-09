/**
 * Support request vocabularies (app-settings.md APP-15).
 * Stored as strings in the database and exposed as OpenAPI string enums by the API.
 */

/** APP-15: what the requester is writing about. */
export enum SupportCategory {
  ACCOUNT = 'ACCOUNT',
  BILLING = 'BILLING',
  SAFETY = 'SAFETY',
  BUG = 'BUG',
  FEEDBACK = 'FEEDBACK',
  OTHER = 'OTHER',
}

export enum SupportRequestStatus {
  OPEN = 'OPEN',
  CLOSED = 'CLOSED',
}
