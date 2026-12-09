import { defineEventHandler } from 'h3';
import { fetchStatus, HttpErrorCode } from '~/core/api/api-errors';
import {
  clearAdminRefreshCookie,
  issueAdminSession,
  readAdminRefreshToken,
} from '~/features/admin/session/server/admin-session-api';
import { callApi, routeError } from '~/core/session/server/session-api';
import { adminRefresh } from '~/core/api/__generated__/server/admin-auth/admin-auth';

/**
 * POST /api/admin-session/refresh — rotates the admin refresh token and
 * returns a new access token. 401 means the admin has to sign in again (12 h
 * absolute end, revoked, or a rotated token replayed); the cookie is gone by then.
 */
export default defineEventHandler(async (event) => {
  const refreshToken = readAdminRefreshToken(event);
  if (!refreshToken) {
    throw routeError(401, HttpErrorCode.UNAUTHENTICATED);
  }

  try {
    const session = await callApi(event, (options) => adminRefresh({ refreshToken }, options));
    return issueAdminSession(event, session);
  } catch (error) {
    if (fetchStatus(error) === 401) clearAdminRefreshCookie(event);
    throw error;
  }
});
