import { ignoreError } from '~/core/analytics/report-error';
import { deviceHeaders } from '~/core/session/device';
import { getAccessToken, refreshSession } from '~/core/session/session';
import { useSessionStore } from '~/core/session/session-store';
import { resolveApiUrls } from './api-url';
import { ApiError, failureFromProblem, WebErrorCode, type ProblemBody } from './api-errors';
import { useRuntimeConfig, useNuxtApp } from '#imports';

/**
 * The one fetch wrapper of the generated service layer (BP-4, mutator of `orval.config.ts`):
 * base URL, device headers, bearer (refreshed first when near expiry, one refresh and retry
 * on 401), `Accept-Language`, and problem+json as an `ApiError` carrying the `ApiFailure`
 * (ENG-95). Features call only generated hooks / services; nothing else talks to the API.
 */

function baseUrl(): string {
  const config = useRuntimeConfig();
  return resolveApiUrls(config.public.apiEndpoint, config.public.useSsl).restUrl;
}

function locale(): string | undefined {
  try {
    const i18n = useNuxtApp().$i18n as { locale?: { value?: string } } | undefined;
    return i18n?.locale?.value;
  } catch {
    // No i18n instance yet: no Accept-Language.
    return undefined;
  }
}

function withHeaders(init: RequestInit, token: string | null, lang?: string): RequestInit {
  const headers = new Headers(init.headers);
  for (const [name, value] of Object.entries(deviceHeaders())) headers.set(name, value);
  if (lang) headers.set('Accept-Language', lang);
  if (token) headers.set('Authorization', `Bearer ${token}`);
  else headers.delete('Authorization');
  return { ...init, headers };
}

async function parse(response: Response): Promise<unknown> {
  if (response.status === 204) return undefined;
  const text = (await response.text().catch(ignoreError('an unreadable body is treated as empty'))) ?? '';
  if (!text) return undefined;
  try {
    return JSON.parse(text);
  } catch {
    // A non-JSON body is kept as text.
    return text;
  }
}

/** Which session signs a call: the member's (default) or the admin's own, never mixed (ADM-1). */
export interface RequestAuth {
  getToken: () => Promise<string | null>;
  /** Refreshes the session after a 401; resolves `true` when a new token is available. */
  refresh: () => Promise<boolean>;
  currentToken: () => string | null;
  /** Called with the API's failure code before it is thrown (e.g. a forced password change). */
  onFailure?: (code: string) => void;
}

const memberAuth: RequestAuth = {
  getToken: getAccessToken,
  refresh: refreshSession,
  currentToken: () => useSessionStore().accessToken,
};

export async function apiFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
  return requestApi<T>(path, init, memberAuth);
}

export async function requestApi<T>(path: string, init: RequestInit, auth: RequestAuth): Promise<T> {
  const url = `${baseUrl()}${path}`;
  const lang = locale();
  const token = await auth.getToken();
  const send = (bearer: string | null) => {
    // A FormData body sets its own multipart boundary.
    const base = init.body instanceof FormData ? init : withJson(init);
    return globalThis.fetch(url, withHeaders(base, bearer, lang));
  };

  let response: Response;
  try {
    response = await send(token);
    if (token && response.status === 401 && (await auth.refresh())) {
      response = await send(auth.currentToken());
    }
  } catch {
    throw new ApiError(WebErrorCode.NETWORK, {}, 0);
  }

  const body = await parse(response);
  if (!response.ok) {
    const failure = failureFromProblem(body as ProblemBody | undefined, response.status);
    auth.onFailure?.(failure.code);
    throw new ApiError(failure.code, failure.extras, response.status);
  }
  return body as T;
}

function withJson(init: RequestInit): RequestInit {
  if (init.body === undefined || init.body === null) return init;
  const headers = new Headers(init.headers);
  if (!headers.has('Content-Type')) headers.set('Content-Type', 'application/json');
  return { ...init, headers };
}

export default apiFetch;
