import { deleteCookie, getCookie, setCookie, type H3Event } from 'h3';
import type { Session } from '~/core/api/__generated__/admin/models';
import type { AdminClientSession } from '../admin-session-types';

/**
 * Server-side half of the admin session, used by server/api/admin-session/*.
 * Same split as the member session (core/session/server): only these routes
 * see the admin refresh token, kept in its own httpOnly cookie so admin and
 * member sessions never mix (ADM-1, ACC-84).
 */

const REFRESH_COOKIE = 'hf_admin_refresh';
const COOKIE_PATH = '/api/admin-session';

/** The API's admin `Session` (admin.md API), as far as the session routes read it. */
export type ApiAdminAuthPayload = Session;

/** Stores the refresh token until the session's absolute end (12 h, ACC-84) and returns what the browser may hold. */
export function issueAdminSession(event: H3Event, payload: ApiAdminAuthPayload): AdminClientSession {
  const maxAge = Math.max(
    0,
    Math.floor((new Date(payload.refreshTokenExpiresAt).getTime() - Date.now()) / 1000),
  );
  setCookie(event, REFRESH_COOKIE, payload.refreshToken, {
    httpOnly: true,
    sameSite: 'strict',
    secure: !import.meta.dev,
    path: COOKIE_PATH,
    maxAge,
  });
  return {
    accessToken: payload.accessToken,
    expiresAt: new Date(payload.accessTokenExpiresAt).getTime(),
    admin: { ...payload.admin, permissions: payload.admin.permissions ?? [] },
    recoveryCodes: payload.recoveryCodes ?? null,
  };
}

export function readAdminRefreshToken(event: H3Event): string | undefined {
  return getCookie(event, REFRESH_COOKIE);
}

export function clearAdminRefreshCookie(event: H3Event) {
  deleteCookie(event, REFRESH_COOKIE, { path: COOKIE_PATH });
}
