import { adminSignOut } from '~/core/api/__generated__/server/admin-auth/admin-auth';
import { defineEventHandler } from 'h3';
import {
  clearAdminRefreshCookie,
  readAdminRefreshToken,
} from '~/features/admin/session/server/admin-session-api';
import { callApi } from '~/core/session/server/session-api';

/**
 * POST /api/admin-session/sign-out — ends this admin session. The browser
 * sends its admin access token, which names the session; the cookie is
 * cleared whatever the API answers.
 */
export default defineEventHandler(async (event) => {
  const hadSession = !!readAdminRefreshToken(event);
  clearAdminRefreshCookie(event);
  if (!hadSession) return { ok: true };

  try {
    await callApi(event, (options) => adminSignOut(options));
  } catch {
    // Already expired or revoked: signed out either way.
  }
  return { ok: true };
});
