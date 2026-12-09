import { deleteCookie, getCookie, getHeader, getRequestIP, setCookie, type H3Event } from 'h3';
import type { AuthPayload } from '~/core/api/__generated__/server/models';
import { routeError } from './route-error';
import type { ClientSession } from '../session-types';

/**
 * Server-side half of the member session, used by server/api/session/*.
 * These routes are the only code that sees a refresh token: they call the API
 * auth mutations, keep the refresh token in an httpOnly cookie and hand the
 * browser just the access token.
 */

const REFRESH_COOKIE = 'hf_refresh';
/** ACC-31: refresh tokens slide to 30 days on each refresh. */
const REFRESH_COOKIE_MAX_AGE = 30 * 24 * 60 * 60;

/** Headers the API needs to attribute the call to this browser (ACC-26, ACC-33). */
function forwardedHeaders(event: H3Event): Record<string, string> {
  const headers: Record<string, string> = {};
  const deviceId = getHeader(event, 'x-device-id');
  const userAgent = getHeader(event, 'user-agent');
  const authorization = getHeader(event, 'authorization');
  const ip = getRequestIP(event, { xForwardedFor: true });
  if (deviceId) headers['x-device-id'] = deviceId;
  if (userAgent) headers['user-agent'] = userAgent;
  if (authorization) headers.authorization = authorization;
  if (ip) headers['x-forwarded-for'] = ip;
  return headers;
}

/**
 * Calls one generated service function on behalf of the browser (ENG-431 (4)): `call` receives the
 * request options carrying the forwarded headers and passes them to the generated function, whose
 * mutator (`serverFetch`) turns a refusal into a `routeError` (ENG-305).
 */
export function callApi<T>(event: H3Event, call: (options: RequestInit) => Promise<T>): Promise<T> {
  return call({ headers: forwardedHeaders(event) });
}

export { routeError };

/** Stores the refresh token and returns what the browser may hold. */
export function issueSession(event: H3Event, payload: AuthPayload): ClientSession {
  setCookie(event, REFRESH_COOKIE, payload.refreshToken, {
    httpOnly: true,
    sameSite: 'lax',
    secure: !import.meta.dev,
    // Only the session routes ever need it.
    path: '/api/session',
    maxAge: REFRESH_COOKIE_MAX_AGE,
  });
  return {
    accessToken: payload.accessToken,
    expiresAt: new Date(payload.accessTokenExpiresAt).getTime(),
    userId: payload.user.id,
    memberStatus: payload.user.status,
    isNewUser: payload.isNewUser,
    needsConsent: payload.needsConsent,
  };
}

export function readRefreshToken(event: H3Event): string | undefined {
  return getCookie(event, REFRESH_COOKIE);
}

export function clearRefreshCookie(event: H3Event) {
  deleteCookie(event, REFRESH_COOKIE, { path: '/api/session' });
}
