import { createStore } from '@/core/store';

/** What the paywall shows for the purchase in flight; `notice` keys live under `subscriptions.notice`. */
export type PurchaseState = {
  status: 'idle' | 'purchasing' | 'verifying' | 'pending' | 'success';
  notice: { kind: 'info' | 'error'; key: string } | null;
};

const IDLE: PurchaseState = { status: 'idle', notice: null };
const store = createStore<PurchaseState>(IDLE);

export const purchaseStore = {
  get: store.get,
  set: store.set,
  reset: () => store.replace(IDLE),
};

export function usePurchaseState(): PurchaseState {
  return store.use();
}
