import { defineStore } from 'pinia';

/**
 * App-wide alert queue: `pushAlert(message, { status })` enqueues,
 * `SharedAppAlerts` (mounted once per layout) renders the stack, and each
 * alert dismisses itself. A store rather than per-component state so an
 * alert outlives the dialog that raised it (a success toast for a dialog
 * that just closed itself has nowhere else to go).
 *
 * WHO PUSHES (ENG-99): composables and stores return a failure (an
 * `ApiFailure` or a code) and never push. The component that called them
 * decides whether to show it inline or push an alert, so double toasts
 * cannot creep in. `pushAlert` is used through Nuxt auto-import only.
 */

export type AlertStatus = 'success' | 'error' | 'info' | 'warning';

export interface AppAlert {
  id: number;
  message: string;
  status: AlertStatus;
}

export interface PushAlertOptions {
  status?: AlertStatus;
  /** ms before auto-dismiss. Errors default longer — they carry the reading. */
  timeout?: number;
  /** Replace whatever is queued instead of stacking. */
  showLastOnly?: boolean;
}

/** Bounded so a burst (a loop of failures) cannot wallpaper the screen. */
const MAX_STACK = 4;
const DEFAULT_TIMEOUT_MS = 4500;
const ERROR_TIMEOUT_MS = 7000;

export const useAlertsStore = defineStore('alerts', {
  state: () => ({
    alerts: [] as AppAlert[],
    /** In state (not module scope) so the store owns all its bookkeeping. */
    nextId: 1,
  }),

  actions: {
    push(message: string, options: PushAlertOptions = {}) {
      const status = options.status ?? 'info';
      const alert: AppAlert = { id: this.nextId++, message, status };

      this.alerts = options.showLastOnly ? [alert] : [...this.alerts, alert].slice(-MAX_STACK);

      const timeout = options.timeout ?? (status === 'error' ? ERROR_TIMEOUT_MS : DEFAULT_TIMEOUT_MS);
      // Deliberately not cleared on manual dismiss or stack eviction:
      // `dismiss` on a gone id is a no-op, ids never recycle, and a timer
      // registry would add more machinery than the 7s no-op it removes.
      setTimeout(() => this.dismiss(alert.id), timeout);
      return alert.id;
    },

    dismiss(id: number) {
      this.alerts = this.alerts.filter((alert) => alert.id !== id);
    },
  },
});

/** Call-site sugar for `useAlertsStore().push`. */
export function pushAlert(message: string, options?: PushAlertOptions) {
  return useAlertsStore().push(message, options);
}
