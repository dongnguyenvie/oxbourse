/**
 * Tier, paid feature, store products and entitlement states (subscriptions.md SUB-1..17).
 * Stored as strings in the database; the API exposes them as OpenAPI string enums.
 */

/** Where a purchase was made. Real money only goes through the stores (P7). */
export enum SubscriptionStore {
  APP_STORE = 'APP_STORE',
  PLAY_STORE = 'PLAY_STORE',
}

/** The store's environment a transaction was made in. */
export enum StoreEnvironment {
  SANDBOX = 'SANDBOX',
  PRODUCTION = 'PRODUCTION',
}

/** Lifecycle of one store transaction (the subscription as the store reports it). */
export enum StoreTransactionStatus {
  ACTIVE = 'ACTIVE',
  GRACE = 'GRACE',
  /** Billing retry after the grace period; no access. */
  ON_HOLD = 'ON_HOLD',
  EXPIRED = 'EXPIRED',
  REVOKED = 'REVOKED',
}

/** SUB-15: state of one granted plan. `ACTIVE` and `GRACE` count; the rest do not. */
export enum EntitlementStatus {
  ACTIVE = 'ACTIVE',
  GRACE = 'GRACE',
  EXPIRED = 'EXPIRED',
  REVOKED = 'REVOKED',
}

/** SUB-25: how a store transaction was discounted. */
export enum StoreOfferType {
  INTRODUCTORY = 'INTRODUCTORY',
  PROMOTIONAL = 'PROMOTIONAL',
  OFFER_CODE = 'OFFER_CODE',
}

/** SUB-29: what granted an entitlement. Only the store grants one here; a fork adds its own sources. */
export enum EntitlementSource {
  STORE = 'STORE',
}

/** Billing period of a product, in months. */
export enum SubscriptionPeriod {
  MONTH_1 = 1,
  MONTH_6 = 6,
  MONTH_12 = 12,
}

/** SUB-4: a member's tier is the highest active subscription; `FREE` without one. */
export enum SubscriptionTier {
  FREE = 'FREE',
  PREMIUM = 'PREMIUM',
}

/**
 * Paid features the API enforces (SUB table "Entitlements"). Not the `entitlements` table, which
 * is a plan granted to a member.
 */
export enum Entitlement {
  PREMIUM = 'PREMIUM',
}
