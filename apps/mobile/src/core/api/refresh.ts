import { API_URL } from '@/core/config';
import { getClientHeaders, getClientInfo } from '@/core/session/device';
import { sessionStore, type SessionPayload } from '@/core/session/session-store';
import { asGlobalError, problemToApiError, reportGlobalError } from './api-errors';

let inFlight: Promise<boolean> | null = null;

/**
 * Rotates the token pair. Single-flight: concurrent callers share one request, because a
 * rotated refresh token presented twice revokes the session (ACC-32).
 * Resolves true when a fresh access token is in the store. Plain fetch, not `apiFetch`: it runs
 * inside it (spec ACC-40).
 */
export function refreshSession(): Promise<boolean> {
  inFlight ??= run().finally(() => {
    inFlight = null;
  });
  return inFlight;
}

async function run(): Promise<boolean> {
  const refreshToken = await sessionStore.getRefreshToken();
  if (!refreshToken) {
    await sessionStore.clear();
    return false;
  }

  let status: number;
  let body: unknown;
  try {
    const res = await fetch(`${API_URL}/v1/auth/sessions/refresh`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', ...getClientHeaders() },
      body: JSON.stringify({ refreshToken, deviceId: getClientInfo().deviceId }),
    });
    status = res.status;
    body = await res.json().catch(() => null);
  } catch {
    // Offline or server down: keep the session and let the operation fail; the next call retries.
    return false;
  }

  if (status >= 200 && status < 300 && body && typeof body === 'object') {
    const payload = ((body as { session?: SessionPayload }).session ?? body) as SessionPayload;
    if (payload.accessToken && payload.refreshToken) {
      await sessionStore.setTokens(payload);
      return true;
    }
  }
  // Maintenance or a too-old build (APP-26) says nothing about the session: keep it, show the gate.
  const global = asGlobalError(problemToApiError(body, status));
  if (global && global.code !== 'CONSENT_REQUIRED') {
    reportGlobalError(global);
    return false;
  }
  // A server error is not a verdict on the session either; only a refusal signs the member out.
  if (status >= 500) return false;
  await sessionStore.clear();
  return false;
}
