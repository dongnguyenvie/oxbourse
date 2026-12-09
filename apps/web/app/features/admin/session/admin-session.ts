import { ignoreError } from '~/core/analytics/report-error';
import { fetchStatus } from '~/core/api/api-errors';
import { useAdminSessionStore } from './admin-session-store';
import type {
  AdminChallengeBody,
  AdminClientSession,
  AdminSignInChallenge,
  AdminTotpSetup,
} from './admin-session-types';

/**
 * Admin session lifecycle in the browser, mirroring core/session/session.ts
 * for the member: the refresh token lives in the `hf_admin_refresh` httpOnly
 * cookie that only server/api/admin-session/* reads; this file only sees
 * access tokens (15 min, ACC-84).
 */

const REFRESH_LEEWAY_MS = 60_000;
const REFRESH_LOCK = 'hf-admin-session-refresh';

let inflightRefresh: Promise<boolean> | null = null;
let onSessionExpired: () => void = () => {};

/** Where to send the admin when a refresh is rejected; set once by the admin guard. */
export function setAdminSessionExpiredHandler(handler: () => void) {
  onSessionExpired = handler;
}

/** Refresh tokens rotate, and a replayed one revokes the session: one refresh at a time across tabs. */
function withRefreshLock<T>(task: () => Promise<T>): Promise<T> {
  if (typeof navigator !== 'undefined' && navigator.locks)
    return navigator.locks.request(REFRESH_LOCK, task) as Promise<T>;
  return task();
}

function requestRefresh(): Promise<AdminClientSession> {
  return withRefreshLock(() => $fetch<AdminClientSession>('/api/admin-session/refresh', { method: 'POST' }));
}

/**
 * Single-flight refresh. A rejected refresh (401) clears the session and calls
 * the expired handler; any other failure keeps the session and resolves `false`.
 */
export function refreshAdminSession(): Promise<boolean> {
  inflightRefresh ??= (async () => {
    const store = useAdminSessionStore();
    try {
      store.setSession(await requestRefresh());
      return true;
    } catch (error) {
      if (fetchStatus(error) !== 401) return false;
      const wasSignedIn = store.status === 'signedIn';
      store.clearSession();
      if (wasSignedIn) onSessionExpired();
      return false;
    }
  })().finally(() => {
    inflightRefresh = null;
  });
  return inflightRefresh;
}

/** First /admin navigation after a load: settles the store out of `unknown`. */
export async function restoreAdminSession(): Promise<void> {
  const store = useAdminSessionStore();
  if (store.status !== 'unknown') return;
  try {
    store.setSession(await requestRefresh());
  } catch {
    // No admin cookie or a rejected one: signed out, the guard sends the admin to sign-in.
    store.clearSession();
  }
}

/** The current admin access token, refreshed first when about to expire. `null` when signed out. */
export async function getAdminAccessToken(): Promise<string | null> {
  const store = useAdminSessionStore();
  if (store.status !== 'signedIn') return null;
  if (store.expiresAt !== null && store.expiresAt - Date.now() < REFRESH_LEEWAY_MS)
    await refreshAdminSession();
  return store.accessToken;
}

/** Step 1: email + password. Throws the `$fetch` error; read it with `fetchFailure` (ENG-304). */
export function adminSignIn(email: string, password: string): Promise<AdminSignInChallenge> {
  return $fetch<AdminSignInChallenge>('/api/admin-session/sign-in', {
    method: 'POST',
    body: { email, password },
  });
}

/** First sign-in: the otpauth URI and secret to enrol an authenticator. */
export function adminTotpSetup(challengeId: string): Promise<AdminTotpSetup> {
  const body: AdminChallengeBody = { challengeId };
  return $fetch<AdminTotpSetup>('/api/admin-session/totp-setup', { method: 'POST', body });
}

/**
 * Step 2: an authenticator or recovery code (`verify`), or the first code of a
 * new authenticator (`confirm`). Signs in and returns the recovery codes when
 * the API issued them (enrolment only).
 */
export async function adminVerifyTotp(
  step: 'verify' | 'confirm',
  challengeId: string,
  code: string,
): Promise<string[] | null> {
  const body: AdminChallengeBody = { challengeId, code };
  const session = await $fetch<AdminClientSession>('/api/admin-session/verify', {
    method: 'POST',
    query: { step },
    body,
  });
  useAdminSessionStore().setSession(session);
  return session.recoveryCodes;
}

/** Ends this admin session. Never throws. */
export async function adminSignOut(): Promise<void> {
  const store = useAdminSessionStore();
  const token = await getAdminAccessToken().catch(ignoreError('signing out without a token is fine'));
  try {
    await $fetch('/api/admin-session/sign-out', {
      method: 'POST',
      headers: token ? { Authorization: `Bearer ${token}` } : {},
    });
  } catch {
    // The route clears the cookie before it calls the API.
  } finally {
    store.clearSession();
  }
}
