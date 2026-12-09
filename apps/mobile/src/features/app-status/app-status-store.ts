import AsyncStorage from '@react-native-async-storage/async-storage';
import type { AppStatusOutputBody, Maintenance as MaintenanceBody } from '@/core/api';
import { ignoreError } from '@/core/observability';
import { createStore } from '@/core/store';
import { storageKey } from '@/core/brand';

const CACHE_KEY = storageKey('appStatus');
const DISMISS_KEY = storageKey('softUpdateDismissed');
/** APP-23: the soft-update banner comes back at most once per 7 days. */
const DISMISS_MS = 7 * 24 * 60 * 60 * 1000;

export type Maintenance = Pick<MaintenanceBody, 'messageEn' | 'messageVi' | 'endsAt'>;

export type AppStatus = Pick<AppStatusOutputBody, 'forceUpdate' | 'softUpdate'> & {
  storeUrl: string | null;
  /** Null when the app is not under maintenance. */
  maintenance: Maintenance | null;
};

type State = AppStatus & { softUpdateDismissed: boolean; checkedAt: number | null };

const store = createStore<State>({
  forceUpdate: false,
  softUpdate: false,
  storeUrl: null,
  maintenance: null,
  softUpdateDismissed: false,
  checkedAt: null,
});

type Dismissal = { version: string; at: number };

export const appStatusStore = {
  get: store.get,

  /** Last known values (APP-27: fail-open, a cold start offline keeps them) and the banner dismissal. */
  async restore(version: string) {
    try {
      const [cached, dismissed] = await Promise.all([
        AsyncStorage.getItem(CACHE_KEY),
        AsyncStorage.getItem(DISMISS_KEY),
      ]);
      const status = cached ? (JSON.parse(cached) as AppStatus) : null;
      const dismissal = dismissed ? (JSON.parse(dismissed) as Dismissal) : null;
      store.set({
        ...(status && store.get().checkedAt === null ? status : {}),
        softUpdateDismissed: Boolean(
          dismissal && dismissal.version === version && Date.now() - dismissal.at < DISMISS_MS,
        ),
      });
    } catch {
      // A broken cache is the same as none.
    }
  },

  /** Fresh values from `appStatus`. */
  apply(status: AppStatus) {
    store.set({ ...status, checkedAt: Date.now() });
    void AsyncStorage.setItem(CACHE_KEY, JSON.stringify(status)).catch(
      ignoreError('storage unavailable: the next start checks again'),
    );
  },

  /** `UPGRADE_REQUIRED` from any request: block now, the next check fills in the store URL. */
  requireUpdate() {
    store.set({ forceUpdate: true });
  },

  /** `MAINTENANCE` from any request, with the message the API sent along. */
  enterMaintenance(maintenance: Maintenance) {
    store.set({ maintenance });
  },

  dismissSoftUpdate(version: string) {
    store.set({ softUpdateDismissed: true });
    void AsyncStorage.setItem(
      DISMISS_KEY,
      JSON.stringify({ version, at: Date.now() } satisfies Dismissal),
    ).catch(ignoreError('storage unavailable: the prompt shows again'));
  },
};

export function useAppStatus(): State {
  return store.use();
}
