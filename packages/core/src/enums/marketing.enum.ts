/**
 * Marketing email consent and campaign vocabularies (notifications.md "Marketing email").
 * Stored as strings in the database and exposed as OpenAPI string enums by the API.
 */

/** MKT-3: where a consent change came from. Persisted; add values, never rename. */
export enum MarketingConsentSource {
  SETTINGS = 'SETTINGS',
  ONBOARDING = 'ONBOARDING',
  UNSUBSCRIBE_LINK = 'UNSUBSCRIBE_LINK',
  ONE_CLICK = 'ONE_CLICK',
  BOUNCE = 'BOUNCE',
  COMPLAINT = 'COMPLAINT',
}

/** MKT-8. */
export enum CampaignSegment {
  ALL_OPTED_IN = 'ALL_OPTED_IN',
  INACTIVE_14_DAYS = 'INACTIVE_14_DAYS',
  INACTIVE_30_DAYS = 'INACTIVE_30_DAYS',
  ONBOARDING_UNFINISHED = 'ONBOARDING_UNFINISHED',
}

/** MKT-11. */
export enum CampaignStatus {
  DRAFT = 'DRAFT',
  SCHEDULED = 'SCHEDULED',
  SENDING = 'SENDING',
  SENT = 'SENT',
  CANCELLED = 'CANCELLED',
}

/** The subset of `MarketingConsentSource` a member may send from the app (`setMarketingEmailOptIn`). */
export const MemberConsentSource = {
  SETTINGS: MarketingConsentSource.SETTINGS,
  ONBOARDING: MarketingConsentSource.ONBOARDING,
} as const;
export type MemberConsentSource = (typeof MemberConsentSource)[keyof typeof MemberConsentSource];
