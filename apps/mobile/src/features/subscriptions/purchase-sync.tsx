import { AnalyticsEvent } from '@repo/core';
import {
  ErrorCode,
  finishTransaction,
  getAvailablePurchases,
  initConnection,
  purchaseErrorListener,
  purchaseUpdatedListener,
  type Purchase,
} from 'expo-iap';
import { useEffect } from 'react';
import { Platform } from 'react-native';
import { attempt } from '@/core/api';
import { reportError, track } from '@/core/observability';
import { purchaseStore } from './purchase-store';
import {
  verifyAppStorePurchase,
  verifyPlayPurchase,
} from '@/core/api/__generated__/subscriptions/subscriptions';

const inFlight = new Set<string>();

/** Notice key for a failed purchase; null when the member cancelled (silent). */
function noticeFor(code: string): { kind: 'info' | 'error'; key: string } | null {
  if (code === ErrorCode.UserCancelled) return null;
  if (code === ErrorCode.Pending || code === ErrorCode.DeferredPayment)
    return { kind: 'info', key: 'pending' };
  if (code === 'PURCHASE_BELONGS_TO_ANOTHER_ACCOUNT')
    return { kind: 'error', key: 'belongsToAnotherAccount' };
  if (code === ErrorCode.NetworkError || code === 'NETWORK' || code === 'STORE_UNAVAILABLE')
    return { kind: 'error', key: 'network' };
  return { kind: 'error', key: 'failed' };
}

/**
 * Listens for purchases for the whole signed-in session (SUB-6, SUB-7): every purchase the
 * store reports, new or replayed after an interruption or restart, goes to the server and is
 * finished / acknowledged only once the server confirms. Mount once, under the API provider.
 */
export function PurchaseSync() {
  useEffect(() => {
    let alive = true;

    async function verify(purchase: Purchase, silent: boolean) {
      if (purchase.purchaseState === 'pending') {
        if (!silent) purchaseStore.set({ status: 'pending', notice: { kind: 'info', key: 'pending' } });
        return;
      }
      const token = purchase.purchaseToken;
      if (!token || inFlight.has(purchase.id)) return;
      inFlight.add(purchase.id);
      if (!silent) purchaseStore.set({ status: 'verifying', notice: null });
      try {
        const ios = Platform.OS === 'ios';
        const play = { productId: purchase.productId, purchaseToken: token };
        const apple = { signedTransaction: token };
        const result = await attempt(async () => {
          await (ios ? verifyAppStorePurchase(apple) : verifyPlayPurchase(play));
        });
        if (!alive) return;
        if (!result.ok) {
          const code = result.error.code;
          if (!silent) {
            track(AnalyticsEvent.PURCHASE_FAILED, { product_id: purchase.productId, reason: code });
            purchaseStore.set({ status: 'idle', notice: noticeFor(code) });
          }
          return;
        }
        await finishTransaction({ purchase, isConsumable: false });
        purchaseStore.set({ status: 'success', notice: null });
      } catch (e) {
        reportError(e, 'subscriptions.verify');
        if (!silent) purchaseStore.set({ status: 'idle', notice: { kind: 'error', key: 'failed' } });
      } finally {
        inFlight.delete(purchase.id);
      }
    }

    const updated = purchaseUpdatedListener((purchase) => void verify(purchase, false));
    const failed = purchaseErrorListener((error) => {
      const code = String(error.code ?? ErrorCode.Unknown);
      if (code !== ErrorCode.UserCancelled) {
        track(AnalyticsEvent.PURCHASE_FAILED, { product_id: error.productId ?? 'unknown', reason: code });
      }
      purchaseStore.set({ status: code === ErrorCode.Pending ? 'pending' : 'idle', notice: noticeFor(code) });
    });

    // On start: connect, then replay purchases the store still holds unfinished. iOS delivers
    // them through the listener; on Android they are the owned, unacknowledged ones.
    void (async () => {
      try {
        await initConnection();
        const owned = await getAvailablePurchases();
        for (const purchase of owned) {
          if (
            Platform.OS === 'android' &&
            'isAcknowledgedAndroid' in purchase &&
            purchase.isAcknowledgedAndroid === false
          ) {
            await verify(purchase, true);
          }
        }
      } catch {
        // Store unavailable (simulator, no Play Services): the paywall shows prices as unavailable.
      }
    })();

    return () => {
      alive = false;
      updated.remove();
      failed.remove();
    };
  }, []);

  return null;
}
