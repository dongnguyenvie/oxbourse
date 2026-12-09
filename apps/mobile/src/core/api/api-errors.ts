import { createEmitter } from '@/core/store';

/**
 * An API refusal as the app handles it (ENG-95): the problem+json `code` with the members of its
 * `extra` object (`attemptsLeft`, `retryAfterSeconds`, `until`, `purgeAt`, ...) and the per-field
 * `errors` of a validation failure. Failures the app raises itself use the same shape (`NETWORK`,
 * `MIC_DENIED`).
 */
export type ApiError = {
  code: string;
  attemptsLeft?: number;
  retryAfterSeconds?: number;
  until?: string;
  purgeAt?: string;
  /** Validation failures: one entry per field (`location` is the request path of the field). */
  fieldErrors?: { location?: string; message?: string }[];
  [extra: string]: unknown;
};

/** A failure no code describes: an unexpected exception, or a response without a body. */
export function internalError(): ApiError {
  return { code: 'INTERNAL' };
}

/** Outcome of a mutation hook (ENG-98). */
export type Result<T = void, E = ApiError> = { ok: true; value: T } | { ok: false; error: E };

export function ok(): Result<void, never>;
export function ok<T>(value: T): Result<T, never>;
export function ok<T>(value?: T): Result<T | undefined, never> {
  return { ok: true, value };
}

export function fail<E = ApiError>(error: E): Result<never, E> {
  return { ok: false, error };
}

/** What `apiFetch` throws for a non-2xx response: the app-level error plus the HTTP status. */
export class ApiRequestError extends Error {
  readonly apiError: ApiError;
  readonly status: number;
  constructor(apiError: ApiError, status: number) {
    super(`API ${status} ${apiError.code}`);
    this.apiError = apiError;
    this.status = status;
  }
}

/** The problem+json body of the API (`Problem` in openapi.yaml), as far as the app reads it. */
type ProblemBody = {
  code?: unknown;
  extra?: Record<string, unknown> | null;
  errors?: { location?: string; message?: string }[] | null;
};

/** An `ApiError` from a problem+json body and its HTTP status (`RATE_LIMITED` for a bare 429). */
export function problemToApiError(body: unknown, status: number): ApiError {
  const problem = (body && typeof body === 'object' ? body : {}) as ProblemBody;
  const code =
    typeof problem.code === 'string' && problem.code
      ? problem.code
      : status === 429
        ? 'RATE_LIMITED'
        : status === 426
          ? 'UPGRADE_REQUIRED'
          : status === 503
            ? 'MAINTENANCE'
            : 'INTERNAL';
  return {
    ...problem.extra,
    code,
    ...(problem.errors?.length ? { fieldErrors: problem.errors } : {}),
  };
}

/**
 * Code and extras of a failed call. A thrown `ApiRequestError` carries them; a `TypeError` from
 * `fetch` (offline, server down) maps to `NETWORK`; anything else to `INTERNAL` (ENG-360), which
 * has no copy of its own and reads as `errors.unknown`.
 */
export function readApiError<E extends ApiError = ApiError>(error: unknown): E {
  if (error instanceof ApiRequestError) return error.apiError as E;
  if (error instanceof TypeError) return { code: 'NETWORK' } as E;
  return internalError() as E;
}

/** Runs a generated service call and returns its outcome as a `Result` (ENG-98): never throws. */
export async function attempt<T>(work: () => Promise<T>): Promise<Result<T>> {
  try {
    return ok(await work());
  } catch (error) {
    return fail(readApiError(error));
  }
}

/** Codes any request can answer with that the app handles globally (APP-26, ACC-27). */
type GlobalErrorCode = 'UPGRADE_REQUIRED' | 'MAINTENANCE' | 'CONSENT_REQUIRED';

/** The error body of a global refusal: `code` plus extra fields such as the maintenance message. */
export type GlobalError = { code: GlobalErrorCode } & Record<string, unknown>;

const CODES = new Set<string>(['UPGRADE_REQUIRED', 'MAINTENANCE', 'CONSENT_REQUIRED']);
const globalErrors = createEmitter<[error: GlobalError]>();

/** The global error an `ApiError` stands for, or null. */
export function asGlobalError(error: ApiError): GlobalError | null {
  return CODES.has(error.code) ? (error as GlobalError) : null;
}

/** Tells the listeners; refresh (plain fetch) calls this too. */
export function reportGlobalError(error: GlobalError) {
  globalErrors.emit(error);
}

/** Subscribes to `UPGRADE_REQUIRED` / `MAINTENANCE` / `CONSENT_REQUIRED` from any request. */
export const onGlobalError = globalErrors.on;
