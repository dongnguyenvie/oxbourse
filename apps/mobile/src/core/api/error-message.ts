import type { TFunction } from 'i18next';
import i18n from 'i18next';
import { formatDate } from '@/shared/utils/format-date';
import type { ApiError } from './api-errors';

const dateParam = (iso: unknown) => (typeof iso === 'string' && iso ? formatDate(iso) : '');

/**
 * Translated message for an API error (ENG-97): `<ns>.errors.<CODE>`, then the shared
 * `errors.<CODE>`, then `errors.unknown`. Every extra is passed as a param; `count` and
 * `seconds` come from `attemptsLeft` / `retryAfterSeconds`, dates are formatted for the locale.
 * `ns` is the feature path without `.errors` (`auth`, `settings.dataExport`), or several tried in order
 * (`['settings', 'auth']`); `null` for shared copy only.
 */
export function errorMessage(
  t: TFunction,
  ns: string | readonly string[] | null,
  error: ApiError,
  params: Record<string, unknown> = {},
): string {
  const options = {
    ...error,
    count: error.attemptsLeft ?? 0,
    // A refusal without `retryAfterSeconds` (the generic guard's bare 429) reads as a minute.
    seconds: error.retryAfterSeconds ?? 60,
    ...params,
    until: dateParam(error.until),
    purgeAt: dateParam(error.purgeAt),
  };
  const keys = [...[ns ?? []].flat().map((n) => `${n}.errors.${error.code}`), `errors.${error.code}`];
  const key = keys.find((k) => i18n.exists(k, options)) ?? 'errors.unknown';
  return t(key, options) as string;
}
