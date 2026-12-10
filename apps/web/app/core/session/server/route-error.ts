import { createError } from 'h3';
import type { RouteErrorData } from '~/core/api/api-errors';

/**
 * ENG-305: the one way a server route fails. The code is both the `statusMessage` and
 * `data.code`, the extras ride in `data.extensions`; the browser reads it with `fetchFailure`.
 */
export function routeError(statusCode: number, code: string, extensions: Record<string, unknown> = {}) {
  const data: RouteErrorData = { code, extensions };
  return createError({ statusCode, statusMessage: code, data });
}
