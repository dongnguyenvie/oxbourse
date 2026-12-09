import i18n from 'i18next';
import { API_URL } from '@/core/config';
import { getClientHeaders } from '@/core/session/device';
import { sessionStore } from '@/core/session/session-store';
import { ApiRequestError, asGlobalError, problemToApiError, reportGlobalError } from './api-errors';
import { refreshSession } from './refresh';

/** Paths that never carry a bearer: the sign-in family, the token rotation itself and the public reads. */
const ANONYMOUS =
  /^\/v1\/(auth\/(apple|google|facebook|email-otp|phone-otp|phone-countries|sessions\/refresh)|account-restores|app\/status|legal-documents)/;

async function send(url: string, init: RequestInit): Promise<Response> {
  const headers = new Headers(init.headers);
  for (const [name, value] of Object.entries(getClientHeaders())) headers.set(name, value);
  headers.set('Accept-Language', i18n.language || 'en');
  if (init.body !== undefined && init.body !== null && !headers.has('Content-Type'))
    headers.set('Content-Type', 'application/json');
  const { accessToken } = sessionStore.get();
  if (accessToken && !ANONYMOUS.test(url)) headers.set('Authorization', `Bearer ${accessToken}`);
  return fetch(`${API_URL}${url}`, { ...init, headers });
}

/**
 * The one fetch wrapper of the generated service layer (Orval `override.mutator`, BP-4): base URL,
 * bearer from the session store (refreshed ahead of expiry and once on a 401), `Accept-Language`,
 * the device headers. A 2xx resolves with the parsed body; anything else throws an `ApiRequestError`
 * carrying the problem+json `code` and extras (`readApiError` reads it), and a global refusal
 * (`UPGRADE_REQUIRED`, `MAINTENANCE`, `CONSENT_REQUIRED`) is also reported to the app shell.
 */
export async function apiFetch<T>(url: string, init: RequestInit = {}): Promise<T> {
  await sessionStore.bootstrap();
  const authed = !ANONYMOUS.test(url);
  if (authed && sessionStore.needsRefresh()) await refreshSession();
  let res = await send(url, init);
  if (res.status === 401 && authed && sessionStore.get().status === 'signedIn') {
    if (await refreshSession()) res = await send(url, init);
  }
  const text = await res.text();
  let body: unknown;
  try {
    body = text ? JSON.parse(text) : undefined;
  } catch {
    // A non-JSON body (an HTML error page from a proxy): the status alone decides.
    body = undefined;
  }
  if (res.ok) return body as T;
  const apiError = problemToApiError(body, res.status);
  const global = asGlobalError(apiError);
  if (global) reportGlobalError(global);
  throw new ApiRequestError(apiError, res.status);
}
