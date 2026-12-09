import { getAvailablePurchases, restorePurchases as syncStorePurchases } from 'expo-iap';
import { useCallback, useEffect, useState } from 'react';
import { Linking, Platform } from 'react-native';
import { SubscriptionStore, type SubscriptionTier } from '@repo/core';
import { mySubscription, restorePurchases } from '@/core/api/__generated__/subscriptions/subscriptions';
import {
  attempt,
  fail,
  internalError,
  ok,
  usePending,
  type ApiError,
  type MySubscription as MySubscriptionBody,
  type Result,
} from '@/core/api';
import { reportError } from '@/core/observability';

/** The plan as the app's tier enum. */
export type MySubscription = Omit<MySubscriptionBody, 'plan'> & { plan: SubscriptionTier };

const STORE_PAGE = Platform.select({
  ios: 'https://apps.apple.com/account/subscriptions',
  default: 'https://play.google.com/store/account/subscriptions',
});

/** The member's plan (SUB-4) for the settings screen, plus restore (SUB-10) and the store's manage page. */
export function useMySubscription() {
  const [subscription, setSubscription] = useState<MySubscription | null>(null);
  const [status, setStatus] = useState<'loading' | 'ready' | 'error'>('loading');
  const [error, setError] = useState<ApiError | null>(null);
  const { pending, track } = usePending();

  const refresh = useCallback(async () => {
    const result = await attempt(mySubscription);
    if (result.ok) {
      setSubscription(result.value.subscription as MySubscription);
      setError(null);
      setStatus('ready');
    } else {
      setError(result.error);
      setStatus((s) => (s === 'ready' ? s : 'error'));
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  /** Re-runs verification for what the store reports; `none` means the store had nothing to restore. */
  const restore = useCallback(
    (): Promise<Result<'restored' | 'none'>> =>
      track(async () => {
        try {
          await syncStorePurchases().catch((e) => reportError(e, 'subscriptions.restore'));
          const owned = await getAvailablePurchases();
          const tokens = owned.map((p) => p.purchaseToken).filter((t): t is string => Boolean(t));
          if (tokens.length === 0) return ok('none');
          const ios = Platform.OS === 'ios';
          const result = await attempt(() =>
            restorePurchases(
              ios
                ? { store: SubscriptionStore.APP_STORE, signedTransactions: tokens }
                : { store: SubscriptionStore.PLAY_STORE, purchaseTokens: tokens },
            ),
          );
          if (!result.ok) return result.error.code === 'INVALID_PURCHASE' ? ok('none') : fail(result.error);
          await refresh();
          return ok('restored');
        } catch (e) {
          reportError(e, 'subscriptions.restore');
          return fail(internalError());
        }
      }),
    [refresh, track],
  );

  const manage = useCallback(
    () => Linking.openURL(subscription?.managementUrl ?? STORE_PAGE),
    [subscription?.managementUrl],
  );

  return { subscription, status, error, pending, reload: refresh, restore, manage };
}
