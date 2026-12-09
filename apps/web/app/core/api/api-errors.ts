import { ErrorCode } from '@repo/core';

/**
 * ENG-300: codes the web app raises itself, beside the API's `ErrorCode` from `@repo/core`:
 * no API answer at all (`NETWORK`, `UNKNOWN`), a refused request in a Nuxt server route
 * (`INVALID_REQUEST`), or a check made before anything is sent (file type, size, length).
 * Keys equal values, as in `ErrorCode`; copy is keyed by them like any API code (ENG-96).
 */
export const WebErrorCode = {
  NETWORK: 'NETWORK',
  UNKNOWN: 'UNKNOWN',
  INVALID_REQUEST: 'INVALID_REQUEST',
  PROVIDER_UNAVAILABLE: 'PROVIDER_UNAVAILABLE',
  UPLOAD_FAILED: 'UPLOAD_FAILED',
  PHOTO_UNREADABLE: 'PHOTO_UNREADABLE',
  PHOTO_TOO_SMALL: 'PHOTO_TOO_SMALL',
  PHOTO_TOO_LARGE: 'PHOTO_TOO_LARGE',
  VIDEO_TYPE: 'VIDEO_TYPE',
  VIDEO_TOO_LARGE: 'VIDEO_TOO_LARGE',
  VIDEO_TOO_LONG: 'VIDEO_TOO_LONG',
  VIDEO_UNREADABLE: 'VIDEO_UNREADABLE',
  SCREENSHOT_TYPE: 'SCREENSHOT_TYPE',
  SCREENSHOT_TOO_LARGE: 'SCREENSHOT_TOO_LARGE',
  TOO_LONG: 'TOO_LONG',
  PROMPT_EMPTY: 'PROMPT_EMPTY',
  INVALID_HEIGHT: 'INVALID_HEIGHT',
  UNSEND_FAILED: 'UNSEND_FAILED',
  CALL_ENDED: 'CALL_ENDED',
  VIDEO_CALLS_UNCHANGED: 'VIDEO_CALLS_UNCHANGED',
} as const;
export type WebErrorCode = (typeof WebErrorCode)[keyof typeof WebErrorCode];

/** The HTTP-level `extensions.code` the API sets from the status (ENG-51), read before the domain code only where named. */
export const HttpErrorCode = {
  UNAUTHENTICATED: 'UNAUTHENTICATED',
  TOO_MANY_REQUESTS: 'TOO_MANY_REQUESTS',
  INTERNAL_SERVER_ERROR: 'INTERNAL_SERVER_ERROR',
} as const;
export type HttpErrorCode = (typeof HttpErrorCode)[keyof typeof HttpErrorCode];

/** A problem+json body (`Problem` in the OpenAPI): the stable `code` and its `extra` members. */
export interface ProblemBody {
  status?: number;
  code?: string;
  detail?: string;
  extra?: Record<string, unknown>;
  errors?: { field?: string; code?: string }[] | null;
}

/** A failed API call (problem+json or no answer) as the UI handles it. */
export function failureFromProblem(body: ProblemBody | undefined, status?: number): ApiFailure {
  if (body?.code) return { code: body.code, extras: body.extra ?? {} };
  if (status === 429) return { code: ErrorCode.RATE_LIMITED, extras: {} };
  if (status === 401) return { code: HttpErrorCode.UNAUTHENTICATED, extras: {} };
  return { code: WebErrorCode.UNKNOWN, extras: {} };
}

/** Thrown by the fetch wrapper (`client.ts`) for every non-2xx answer or network failure. */
export class ApiError extends Error {
  readonly failure: ApiFailure;
  constructor(
    code: string,
    extras: Record<string, unknown>,
    readonly status: number,
  ) {
    super(code);
    this.failure = { code, extras };
  }
}

/** ENG-95: any thrown error as a failure; an `ApiError` carries its own, anything else is `UNKNOWN`. */
export function errorFailure(error: unknown): ApiFailure {
  if (error instanceof ApiError) return error.failure;
  if (isApiFailure(error)) return error;
  return { code: WebErrorCode.UNKNOWN, extras: {} };
}

/** A failed call as the UI handles it: the API code and its extras (ENG-95). */
export interface ApiFailure {
  code: string;
  extras: Record<string, unknown>;
}

/**
 * ENG-302: what an action that hands back data returns; an action without data returns
 * `ApiFailure | null`, `null` meaning it succeeded.
 */
export type ActionResult<T> = { data: T; failure: null } | { data: null; failure: ApiFailure };

export function isApiFailure(value: unknown): value is ApiFailure {
  return typeof value === 'object' && value !== null && 'code' in value && 'extras' in value;
}

export function apiFailure(code: string, extras: Record<string, unknown> = {}): ApiFailure {
  return { code, extras };
}

/**
 * Error body of a Nuxt server route (`server/api/session/*`, `server/api/admin-session/*`):
 * the code, also in `statusMessage`, and its extras, passed through from the API's
 * `extensions.originalError` (ACC-91) or set by the route (ENG-305).
 */
export interface RouteErrorData {
  code: string;
  extensions?: Record<string, unknown>;
}

/** A rejected `$fetch` / ofetch call: the response status and the parsed error body. */
interface FetchError {
  statusCode?: number;
  data?: { data?: RouteErrorData };
}

/** The HTTP status of a rejected `$fetch` call; `undefined` when no response came back. */
export function fetchStatus(error: unknown): number | undefined {
  return (error as FetchError | null)?.statusCode;
}

/**
 * ENG-304: a rejected `$fetch` call to a Nuxt server route as a failure: the route's code and
 * extras; with no code, `NETWORK` when nothing (or the route's 502) came back, else `UNKNOWN`.
 */
export function fetchFailure(error: unknown): ApiFailure {
  if (isApiFailure(error)) return error;
  const data = (error as FetchError | null)?.data?.data;
  if (data?.code) return apiFailure(data.code, data.extensions ?? {});
  const status = fetchStatus(error);
  return apiFailure(status === 502 || status === undefined ? WebErrorCode.NETWORK : WebErrorCode.UNKNOWN);
}
