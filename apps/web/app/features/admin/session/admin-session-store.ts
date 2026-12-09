import { defineStore } from 'pinia';
import type { AdminClientSession, AdminProfile } from './admin-session-types';

export type AdminSessionStatus = 'unknown' | 'signedOut' | 'signedIn';

interface AdminSessionState {
  status: AdminSessionStatus;
  accessToken: string | null;
  /** Epoch milliseconds. */
  expiresAt: number | null;
  admin: AdminProfile | null;
}

/**
 * The admin session, in memory only (no `persist`): a reload starts in
 * `unknown` and restores from the admin refresh cookie on the first /admin
 * navigation. Kept apart from the member session store (ADM-1).
 */
export const useAdminSessionStore = defineStore('admin-session', {
  state: (): AdminSessionState => ({
    status: 'unknown',
    accessToken: null,
    expiresAt: null,
    admin: null,
  }),

  getters: {
    permissions: (state): string[] => state.admin?.permissions ?? [],
  },

  actions: {
    setSession(session: AdminClientSession) {
      this.accessToken = session.accessToken;
      this.expiresAt = session.expiresAt;
      this.admin = session.admin;
      this.status = 'signedIn';
    },

    setAdmin(admin: AdminProfile) {
      this.admin = admin;
    },

    clearSession() {
      this.accessToken = null;
      this.expiresAt = null;
      this.admin = null;
      this.status = 'signedOut';
    },
  },
});
