import { resolveApiUrls } from '~/core/api/api-url';
import { failureFromProblem, WebErrorCode, type ProblemBody } from '~/core/api/api-errors';
import { useRuntimeConfig } from '#imports';
import { routeError } from '~/core/session/server/route-error';

/**
 * The mutator of the `server` output in `orval.config.ts` (ENG-431 (4)): the generated functions the
 * Nuxt session routes call. Base URL from the runtime config, the headers `callApi` passes in
 * `init`, and every refusal as a `routeError` (ENG-305): a problem+json answer keeps the API's
 * status (4xx, else 400) and `code`/`extras`; an unreachable API is 502 `NETWORK`.
 */
export async function serverFetch<T>(path: string, init: RequestInit = {}): Promise<T> {
  const { restUrl } = resolveApiUrls(useRuntimeConfig().public.apiEndpoint, useRuntimeConfig().public.useSsl);
  let response: Response;
  try {
    response = await fetch(`${restUrl}${path}`, init);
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

export default serverFetch;
