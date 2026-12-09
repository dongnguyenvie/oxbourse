import { AnalyticsEvent } from '@repo/core';
import {
  fetchProducts,
  initConnection,
  isEligibleForIntroOfferIOS,
  requestPurchase,
  type ProductSubscription,
} from 'expo-iap';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { Platform } from 'react-native';
import { sessionStore } from '@/core/session';
import { subscriptionProducts } from '@/core/api/__generated__/subscriptions/subscriptions';
import { attempt, internalError, type ApiError, type SubscriptionProduct } from '@/core/api';
import { reportError, track } from '@/core/observability';
import { purchaseStore } from '../purchase-store';

export type PaywallOption = {
  productId: string;
  periodMonths: number;
  /** Localised store price for the whole period. */
  price: string;
  /** Localised per-month price, when the store gave a number. */
  perMonth: string | null;
  bestValue: boolean;
  offerToken?: string;
  /** SUB-24: free trial the store says this member can start; null when none or not eligible. */
  trial: { count: number; unit: 'day' | 'week' | 'month' | 'year' } | null;
};

const ISO_UNITS = { D: 'day', W: 'week', M: 'month', Y: 'year' } as const;

/** Play's ISO-8601 billing period of the free phase (P7D, P1W, P1M). */
function playTrial(offer: {
  pricingPhasesAndroid?: {
    pricingPhaseList: { billingPeriod: string; billingCycleCount: number; priceAmountMicros: string }[];
  } | null;
}): PaywallOption['trial'] {
  const phase = offer.pricingPhasesAndroid?.pricingPhaseList.find((p) => Number(p.priceAmountMicros) === 0);
  const match = phase?.billingPeriod.match(/^P(\d+)([DWMY])$/);
  if (!phase || !match) return null;
  return {
    count: Number(match[1]) * Math.max(1, phase.billingCycleCount),
    unit: ISO_UNITS[match[2] as keyof typeof ISO_UNITS],
  };
}

type Catalog = SubscriptionProduct[];

function perMonth(product: ProductSubscription, months: number): string | null {
  if (product.price == null || !product.currency || months <= 1) return null;
  try {
    return new Intl.NumberFormat(undefined, { style: 'currency', currency: product.currency }).format(
      product.price / months,
    );
  } catch {
    // Unknown currency code on this device: no per-month price.
    return null;
  }
}

/** Catalog from the API, localised prices from the store (SUB-5), and the purchase call (SUB-6, SUB-9). */
export function usePaywall() {
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const [storeProducts, setStoreProducts] = useState<ProductSubscription[] | null>(null);
  /** Product ids the App Store says this member can still get the free trial on. */
  const [trialEligible, setTrialEligible] = useState<Set<string>>(new Set());
  const [status, setStatus] = useState<'loading' | 'ready' | 'error'>('loading');
  const [error, setError] = useState<ApiError | null>(null);

  const load = useCallback(async () => {
    setStatus('loading');
    setError(null);
    const result = await attempt(subscriptionProducts);
    if (!result.ok) {
      setError(result.error);
      return setStatus('error');
    }
    const products = result.value.products ?? [];
    setCatalog(products);
    try {
      await initConnection();
      const found = await fetchProducts({
        skus: products.map((p) => p.productId),
        type: 'subs',
      });
      const subs = (found ?? []).filter((p): p is ProductSubscription => p.type === 'subs');
      if (Platform.OS === 'ios') {
        const eligible = new Set<string>();
        for (const product of subs) {
          if (
            !('introductoryPricePaymentModeIOS' in product) ||
            product.introductoryPricePaymentModeIOS !== 'free-trial'
          )
            continue;
          const group = product.subscriptionGroupIdIOS;
          if (
            group &&
            (await isEligibleForIntroOfferIOS(group).catch((e) => {
              reportError(e, 'subscriptions.trialEligibility');
              return false;
            }))
          )
            eligible.add(product.id);
        }
        setTrialEligible(eligible);
      }
      setStoreProducts(subs);
      if (subs.length === 0) setError(internalError());
      setStatus(subs.length > 0 ? 'ready' : 'error');
    } catch (e) {
      reportError(e, 'subscriptions.products');
      setError(internalError());
      setStatus('error');
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const options = useMemo<PaywallOption[]>(() => {
    if (!catalog || !storeProducts) return [];
    const list: PaywallOption[] = [];
    for (const item of catalog) {
      const product = storeProducts.find((p) => p.id === item.productId);
      if (!product) continue;
      const offers =
        'subscriptionOffers' in product
          ? (product.subscriptionOffers ?? []).filter((o) => o.offerTokenAndroid)
          : [];
      // Play lists only the offers this member can get, so a tagged free-trial offer means eligible.
      const trialOffer = offers.find((o) => o.offerTagsAndroid?.includes('trial'));
      const offer = trialOffer ?? offers[0];
      let trial: PaywallOption['trial'] = null;
      if (Platform.OS === 'ios') {
        if (trialEligible.has(product.id) && 'introductoryPriceSubscriptionPeriodIOS' in product) {
          const unit = product.introductoryPriceSubscriptionPeriodIOS;
          const count = Number(product.introductoryPriceNumberOfPeriodsIOS ?? 1) || 1;
          if (unit && unit !== 'empty') trial = { count, unit };
        }
      } else if (trialOffer) {
        trial = playTrial(trialOffer);
      }
      list.push({
        productId: item.productId,
        periodMonths: item.periodMonths,
        price: product.displayPrice,
        perMonth: perMonth(product, item.periodMonths),
        bestValue: false,
        offerToken: offer?.offerTokenAndroid ?? undefined,
        trial,
      });
    }
    list.sort((a, b) => a.periodMonths - b.periodMonths);
    // Best value: the longest period.
    const longest = list.at(-1);
    if (longest && list.length > 1) longest.bestValue = true;
    return list;
  }, [catalog, storeProducts, trialEligible]);

  /** Opens the store sheet; the outcome arrives through `PurchaseSync`. */
  const buy = useCallback(async (option: PaywallOption) => {
    const userId = sessionStore.get().member?.id;
    if (!userId) return;
    track(AnalyticsEvent.PURCHASE_STARTED, { product_id: option.productId });
    purchaseStore.set({ status: 'purchasing', notice: null });
    try {
      await requestPurchase({
        type: 'subs',
        request:
          Platform.OS === 'ios'
            ? { apple: { sku: option.productId, appAccountToken: userId } }
            : {
                google: {
                  skus: [option.productId],
                  obfuscatedAccountId: userId,
                  subscriptionOffers: option.offerToken
                    ? [{ sku: option.productId, offerToken: option.offerToken }]
                    : undefined,
                },
              },
      });
    } catch {
      // The error listener in `PurchaseSync` reports it (cancel stays silent).
      if (purchaseStore.get().status === 'purchasing') purchaseStore.set({ status: 'idle' });
    }
  }, []);

  return { options, status, error, reload: load, buy };
}
