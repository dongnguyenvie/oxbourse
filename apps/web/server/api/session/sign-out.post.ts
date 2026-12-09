import { defineEventHandler } from 'h3';
import { callRest, clearRefreshCookie, readRefreshToken } from '~/core/session/server/session-api';
import { useRuntimeConfig } from '#imports';

/**
 * POST /api/session/sign-out — ends this browser's session only (WEB-13,
 * ACC-37). The browser sends its access token, which names the session; the
 * cookie is cleared whatever the API answers, so sign-out always works locally.
 */
export default defineEventHandler(async (event) => {
  const hadSession = !!readRefreshToken(event);
  clearRefreshCookie(event);
  if (!hadSession) return { ok: true };

  try {
    await callRest(event, useRuntimeConfig(event), 'POST', '/v1/auth/sign-out');
  } catch {
    // An expired or already revoked session is signed out as far as the member is concerned.
  }
  return { ok: true };
});
