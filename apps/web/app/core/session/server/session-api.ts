import { createError, deleteCookie, getCookie, getHeader, getRequestIP, setCookie, type H3Event } from 'h3';
import { resolveApiUrls } from '~/core/api/api-url';
import {
  failureFromProblem,
  WebErrorCode,
  type ProblemBody,
  type RouteErrorData,
} from '~/core/api/api-errors';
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

/** `AuthPayload` (ACC-90), as far as the session routes read it. */
export interface ApiAuthPayload {
  accessToken: string;
  accessTokenExpiresAt: string;
  refreshToken: string;
  isNewUser: boolean;
  needsConsent: boolean;
  user: { id: string; status: string };
}

interface ApiConfig {
  public: { apiEndpoint?: unknown; useSsl?: unknown };
}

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
 * Calls one REST operation of the Rust API on behalf of the browser (member session routes). A
 * problem+json answer becomes an h3 error with the API's status and its `code` and `extra`
 * in `data`; an unreachable API is 502.
 */
export async function callRest<T>(
  event: H3Event,
  config: ApiConfig,
  method: 'GET' | 'POST',
  path: string,
  body?: unknown,
): Promise<T> {
  const { restUrl } = resolveApiUrls(config.public.apiEndpoint, config.public.useSsl);
  let response: Response;
  try {
    response = await fetch(`${restUrl}${path}`, {
      method,
      headers: {
        ...forwardedHeaders(event),
        ...(body === undefined ? {} : { 'content-type': 'application/json' }),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
  } catch {
    throw routeError(502, WebErrorCode.NETWORK);
  }
  const text = await response.text();
  let parsed: unknown;
  try {
    parsed = text ? JSON.parse(text) : undefined;
  } catch {
    // A non-JSON body (proxy error page) is treated as no body.
    parsed = undefined;
  }
  if (!response.ok) {
    const failure = failureFromProblem(parsed as ProblemBody | undefined, response.status);
    const statusCode = response.status >= 400 && response.status < 500 ? response.status : 400;
    throw routeError(statusCode, failure.code, failure.extras);
  }
  return parsed as T;
}

/**
 * ENG-305: the one way a server route fails. The code is both the `statusMessage` and
 * `data.code`, the extras ride in `data.extensions`; the browser reads it with `fetchFailure`.
 */
export function routeError(statusCode: number, code: string, extensions: Record<string, unknown> = {}) {
  const data: RouteErrorData = { code, extensions };
  return createError({ statusCode, statusMessage: code, data });
}

/** Stores the refresh token and returns what the browser may hold. */
export function issueSession(event: H3Event, payload: ApiAuthPayload): ClientSession {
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
