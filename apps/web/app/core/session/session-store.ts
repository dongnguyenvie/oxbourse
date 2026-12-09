import { defineStore } from 'pinia';
import type { ClientSession } from './session-types';

export type SessionStatus = 'loading' | 'signedOut' | 'signedIn';

interface SessionState {
  status: SessionStatus;
  accessToken: string | null;
  /** Epoch milliseconds. */
  expiresAt: number | null;
  userId: string | null;
  memberStatus: string | null;
  isNewUser: boolean;
  needsConsent: boolean;
}

/**
 * The member session, in memory only. Deliberately has no `persist` option:
 * the access token must never reach localStorage. A reload starts in
 * `loading` and restores from the refresh cookie (see session.ts).
 */
export const useSessionStore = defineStore('session', {
  state: (): SessionState => ({
    status: 'loading',
    accessToken: null,
    expiresAt: null,
    userId: null,
    memberStatus: null,
    isNewUser: false,
    needsConsent: false,
  }),

  actions: {
    setSession(session: ClientSession) {
      this.accessToken = session.accessToken;
      this.expiresAt = session.expiresAt;
      this.userId = session.userId;
      this.memberStatus = session.memberStatus;
      // A refresh does not create an account; keep what sign-in reported.
      this.isNewUser = session.isNewUser || (this.status === 'signedIn' && this.isNewUser);
      this.needsConsent = session.needsConsent;
      this.status = 'signedIn';
    },

    clearSession() {
      this.accessToken = null;
      this.expiresAt = null;
      this.userId = null;
      this.memberStatus = null;
      this.isNewUser = false;
      this.needsConsent = false;
      this.status = 'signedOut';
    },
  },
});
