/** Store catalog and plan rank shared by api, web and mobile (subscriptions.md). */
import { Entitlement, SubscriptionPeriod, SubscriptionTier } from '../enums/subscription.enum';

/** SUB entitlements table: which tier grants what. One generic PREMIUM entitlement. */
export const TIER_ENTITLEMENTS: Record<SubscriptionTier, readonly Entitlement[]> = {
  [SubscriptionTier.FREE]: [],
  [SubscriptionTier.PREMIUM]: [Entitlement.PREMIUM],
};

export interface SubscriptionProductDef {
  /** Same id on App Store and Google Play (Products table). */
  id: string;
  tier: Exclude<SubscriptionTier, SubscriptionTier.FREE>;
  periodMonths: SubscriptionPeriod;
}

const product = (
  tier: SubscriptionProductDef['tier'],
  periodMonths: SubscriptionPeriod,
): SubscriptionProductDef => ({ id: `bp_${tier.toLowerCase()}_${periodMonths}m`, tier, periodMonths });

/** Store product catalog. Prices live in the store consoles (SUB-5). */
export const SUBSCRIPTION_PRODUCTS: readonly SubscriptionProductDef[] = [
  product(SubscriptionTier.PREMIUM, SubscriptionPeriod.MONTH_1),
  product(SubscriptionTier.PREMIUM, SubscriptionPeriod.MONTH_6),
  product(SubscriptionTier.PREMIUM, SubscriptionPeriod.MONTH_12),
];

export const subscriptionProductById = (id: string): SubscriptionProductDef | undefined =>
  SUBSCRIPTION_PRODUCTS.find((p) => p.id === id);

/** Higher plan wins when a member has several active entitlements (SUB-4). */
export const TIER_RANK: Record<SubscriptionTier, number> = {
  [SubscriptionTier.FREE]: 0,
  [SubscriptionTier.PREMIUM]: 1,
};

/** A tier a member can buy (every tier but `FREE`), as the string codegen types and route params carry. */
export type PaidTier = Exclude<`${SubscriptionTier}`, 'FREE'>;

/**
 * Where a member came from to a paywall: the `entry_point` of the paywall analytics events and
 * the paywall route param. A fork adds its own entries.
 */
export const PAYWALL_ENTRIES = ['settings'] as const;
export type PaywallEntry = (typeof PAYWALL_ENTRIES)[number];
