/**
 * Member onboarding enums (MemberStatus lives in auth.enum) (accounts.md).
 * Stored as strings in the database and exposed as OpenAPI string enums by the API.
 */

/** ACC-180: the onboarding step; `NAME` until the first name is saved, then `DONE`. */
export enum OnboardingStep {
  NAME = 'NAME',
  DONE = 'DONE',
}

/** UI and email language; default `EN` (SUMMARY decision 4). */
export enum Locale {
  EN = 'en',
  VI = 'vi',
}

/** ACC-140..145: personal data export. */
export enum DataExportStatus {
  PENDING = 'PENDING',
  READY = 'READY',
  FAILED = 'FAILED',
  EXPIRED = 'EXPIRED',
}
