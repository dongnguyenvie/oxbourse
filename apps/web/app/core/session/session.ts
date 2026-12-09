import { ignoreError } from '~/core/analytics/report-error';
import { fetchStatus } from '~/core/api/api-errors';
import { deviceHeaders, sessionDevice } from './device';
import { useSessionStore } from './session-store';
import type { ClientSession, SignInMethod, SignInRequest } from './session-types';

/**
 * Member session lifecycle in the browser. The refresh token lives in an
 * httpOnly cookie that only the Nuxt session routes (server/api/session/*)
 * read; this file only ever sees access tokens.
 */

/** Refresh this long before the access token (15 min, ACC-30) expires. */
const REFRESH_LEEWAY_MS = 60_000;
const REFRESH_LOCK = 'hf-session-refresh';

let inflightRefresh: Promise<boolean> | null = null;
let onSessionExpired: () => void = () => {};

/** Where to send the member when a refresh is rejected; set once by the api plugin. */
export function setSessionExpiredHandler(handler: () => void) {
  onSessionExpired = handler;
}

/**
 * Refresh tokens rotate and a rotated one presented again revokes the session
 * (ACC-31, ACC-32), so refreshes are serialised: one in flight per tab, and a
 * Web Lock across tabs, which share the cookie. A tab that waited on the lock
 * simply refreshes again with the cookie the previous holder left behind.
 */
function withRefreshLock<T>(task: () => Promise<T>): Promise<T> {
  if (typeof navigator !== 'undefined' && navigator.locks) {
    return navigator.locks.request(REFRESH_LOCK, task) as Promise<T>;
  }
  return task();
}

async function requestRefresh(): Promise<ClientSession> {
  return withRefreshLock(() =>
    $fetch<ClientSession>('/api/session/refresh', { method: 'POST', headers: deviceHeaders() }),
  );
}

/**
 * Single-flight refresh. Resolves `true` with the store holding a fresh token.
 * A rejected refresh (401: expired, revoked, rotated) clears the session and
 * calls the expired handler; any other failure (API down) leaves the session
 * as it is and resolves `false`, so a blip does not sign the member out.
 */
export function refreshSession(): Promise<boolean> {
  inflightRefresh ??= (async () => {
    const store = useSessionStore();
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

/**
 * On page load: the access token is gone with the old page, the refresh
 * cookie is not. Always settles the store out of `loading`.
 */
export async function restoreSession(): Promise<void> {
  const store = useSessionStore();
  try {
    store.setSession(await requestRefresh());
  } catch {
    // No or a dead refresh cookie, or the API is down: the member starts signed out.
    store.clearSession();
  }
}

/**
 * The current access token, refreshed first when it is about to expire.
 * `null` when signed out.
 */
export async function getAccessToken(): Promise<string | null> {
  const store = useSessionStore();
  if (store.status !== 'signedIn') return null;
  if (store.expiresAt !== null && store.expiresAt - Date.now() < REFRESH_LEEWAY_MS) {
    await refreshSession();
  }
  return store.accessToken;
}

/**
 * Sign in with a verified OTP or a Google / Apple id token. `input` is the API
 * mutation input without `device`, which is added here. Throws the `$fetch`
 * error; read it with `fetchFailure` (ENG-304).
 */
export async function signIn(method: SignInMethod, input: Record<string, unknown>): Promise<void> {
  const body: SignInRequest = { method, input: { ...input, device: sessionDevice() } };
  const session = await $fetch<ClientSession>('/api/session/sign-in', {
    method: 'POST',
    headers: deviceHeaders(),
    body,
  });
  useSessionStore().setSession(session);
}

/** Ends this browser's session only (WEB-13, ACC-37). Never throws. */
export async function signOut(): Promise<void> {
  const store = useSessionStore();
  const token = await getAccessToken().catch(ignoreError('signing out without a token is fine'));
  try {
    await $fetch('/api/session/sign-out', {
      method: 'POST',
      headers: { ...deviceHeaders(), ...(token ? { Authorization: `Bearer ${token}` } : {}) },
    });
  } catch {
    // The route clears the cookie before it calls the API; nothing to undo here.
  } finally {
    store.clearSession();
  }
}
