import { defineEventHandler, getHeader } from 'h3';
import { fetchStatus, HttpErrorCode } from '~/core/api/api-errors';
import {
  callRest,
  clearRefreshCookie,
  issueSession,
  readRefreshToken,
  routeError,
  type ApiAuthPayload,
} from '~/core/session/server/session-api';
import { useRuntimeConfig } from '#imports';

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
    const result = await callRest<{ session: ApiAuthPayload }>(
      event,
      useRuntimeConfig(event),
      'POST',
      '/v1/auth/sessions/refresh',
      { refreshToken, deviceId },
    );
    return issueSession(event, result.session);
  } catch (error) {
    // Expired, revoked or already rotated (ACC-32): the cookie is dead either way.
    if (fetchStatus(error) === 401) clearRefreshCookie(event);
    throw error;
  }
});
