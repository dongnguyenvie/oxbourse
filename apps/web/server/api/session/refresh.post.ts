import { defineEventHandler, getHeader } from 'h3';
import { refreshSession } from '~/core/api/__generated__/server/auth/auth';
import { fetchStatus, HttpErrorCode } from '~/core/api/api-errors';
import {
  callApi,
  clearRefreshCookie,
  issueSession,
  readRefreshToken,
  routeError,
} from '~/core/session/server/session-api';

/**
 * POST /api/session/refresh — rotates the refresh token in the cookie and
 * returns a new access token. Called on page load to restore the session and
 * whenever the access token is about to expire or was rejected. 401 means the
 * member has to sign in again; the cookie is gone by then.
 */
export default defineEventHandler(async (event) => {
  const refreshToken = readRefreshToken(event);
  // The session is bound to the browser's device id (ACC-33); without one the API cannot match it.
  const deviceId = getHeader(event, 'x-device-id');
  if (!refreshToken || !deviceId) {
    throw routeError(401, HttpErrorCode.UNAUTHENTICATED);
  }

  try {
    const result = await callApi(event, (options) => refreshSession({ refreshToken, deviceId }, options));
    return issueSession(event, result.session);
  } catch (error) {
    // Expired, revoked or already rotated (ACC-32): the cookie is dead either way.
    if (fetchStatus(error) === 401) clearRefreshCookie(event);
    throw error;
  }
});
